use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    CommentRepository, NewComment, NotWritten, SentTo, WriteStored, WrittenComment,
};
use crate::comments::{COMMENT_CAPS, CommentText, CommentTextError};
use crate::members::Member;
use crate::members::application::{
    MemberRepository, OperatorEmail, OperatorEmailSender, RepositoryError, may_write,
};
use crate::problems::{PostingCap, REPEAT_WINDOW};

/// A **Member** sending the form that writes a **Comment** or a **Reply**.
#[derive(Debug, Clone, Copy)]
pub struct WriteCommentRequest<'a> {
    /// The **Member** who writes it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the new **Comment** takes, issued by the caller.
    pub id: Uuid,
    /// The **Post** it is written under, or the **Comment** it answers.
    pub sent_to: SentTo,
    /// The text, as typed.
    pub text: &'a str,
}

/// What became of a **Comment** that was not refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentWritten {
    /// It was stored.
    Stored(WrittenComment),
    /// It was stored and filled this site-wide cap: commenting is closed for everyone until the
    /// window rolls over, and the **Operator** was emailed, though the email may have failed.
    StoredFillingSiteCap(WrittenComment, PostingCap),
    /// The **Member** wrote the same in the same place within the [`REPEAT_WINDOW`]; nothing was
    /// stored, and this is the first one.
    Repeat(WrittenComment),
}

impl CommentWritten {
    /// The **Comment** it leads to: the one stored, or the first one of a repeat.
    #[must_use]
    pub const fn comment(&self) -> WrittenComment {
        match self {
            Self::Stored(comment)
            | Self::StoredFillingSiteCap(comment, _)
            | Self::Repeat(comment) => *comment,
        }
    }
}

/// Why a **Comment** was not written. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WriteCommentError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// What was typed breaks a rule of the text.
    #[error(transparent)]
    Text(#[from] CommentTextError),
    /// The **Post** or the **Comment** answered is not there or not open, the **Member** already
    /// wrote it there before the [`REPEAT_WINDOW`], the **Comment** takes no more **Replies**, or a
    /// cap is reached.
    #[error(transparent)]
    NotWritten(#[from] NotWritten),
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** writes a **Comment** under a **Post** of either kind, or a **Reply**, at `now`
/// (spec #480), which appears on the site at once. This is the one way a **Comment** is written.
///
/// The checks run in this order, and the first that fails answers: the **Member's** consent is to
/// the **Privacy notice** in force; they may write, as [`may_write`] answers; the text keeps its
/// rules, once cleaned; the **Post**, then the **Comment** answered, are there and not **Hidden**;
/// the **Member** has not written the same text in the same place already; the **Comment** a
/// **Reply** would hang under takes one more; and no cap of [`COMMENT_CAPS`] is reached, the
/// site-wide ones first, then the **Member's**, whose first day starts when they consented. The
/// last four are as [`CommentRepository::write`] judges them. How old the **Post** is does not
/// count: no thread closes with time.
///
/// The same text written again within the [`REPEAT_WINDOW`] is answered as
/// [`CommentWritten::Repeat`], and later refused as [`NotWritten::AlreadyWritten`].
///
/// The **Comment** that fills a site-wide cap is stored, and the **Operator** is emailed; a failed
/// email changes nothing, since the **Comment** is there whether or not they hear of it.
///
/// # Errors
///
/// [`WriteCommentError`], naming the first check that failed, or that storage failed.
pub async fn write_comment<M: MemberRepository, C: CommentRepository, O: OperatorEmailSender>(
    members: &M,
    comments: &C,
    operator: &O,
    request: WriteCommentRequest<'_>,
    now: OffsetDateTime,
) -> Result<CommentWritten, WriteCommentError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(WriteCommentError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(WriteCommentError::Blocked);
    }
    let comment = NewComment {
        id: request.id,
        text: CommentText::new(request.text)?,
        written_at: now,
    };
    let caps = COMMENT_CAPS.in_force(member.consented_at(), now);
    match comments
        .write(&comment, request.sent_to, member.id(), &caps)
        .await?
    {
        Ok(WriteStored {
            comment,
            fills_site_cap: None,
        }) => Ok(CommentWritten::Stored(comment)),
        Ok(WriteStored {
            comment,
            fills_site_cap: Some(cap),
        }) => {
            let email = OperatorEmail::CommentingCapFilled {
                number: comment.number,
                cap,
            };
            // A failed email fails nothing: the sender logged why, and the Comment stands.
            let _ = operator.tell_operator(&email).await;
            Ok(CommentWritten::StoredFillingSiteCap(comment, cap))
        }
        Err(NotWritten::AlreadyWritten(earlier)) if now - earlier.written_at < REPEAT_WINDOW => {
            Ok(CommentWritten::Repeat(earlier.comment))
        }
        Err(refused) => Err(refused.into()),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryComments, KeptComment};
    use super::super::ports::{EarlierComment, ReplyPlace};
    use super::super::remove_comment::remove_comment;
    use super::*;
    use crate::comments::CommentState::{Hidden, Placeholder, Shown};
    use crate::comments::REPLIES_PER_COMMENT_MAX;
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::{CapReached, PostNumber, Remover, Wait};
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    const IN_FORCE: u32 = 1;
    const TEXT: &str = "A mí también me pasa.";
    const PROBLEM: PostNumber = PostNumber::problem(1);
    /// Numbered as the **Problem** is, since each kind counts by itself.
    const SOLUTION: PostNumber = PostNumber::solution(1);

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    /// A **Problem** and a **Solution**, with no **Comments**.
    fn posts() -> InMemoryComments {
        InMemoryComments::default()
            .with_post(PROBLEM)
            .with_post(SOLUTION)
    }

    /// Ana writing [`TEXT`] to `sent_to`.
    fn request(ana: &Member, sent_to: SentTo) -> WriteCommentRequest<'_> {
        WriteCommentRequest {
            member: ana,
            consent_version: IN_FORCE,
            id: Uuid::from_u128(7),
            sent_to,
            text: TEXT,
        }
    }

    /// `request` is sent to the site of `members`, whose **Operator** nobody asks about.
    fn send(
        members: &InMemoryMembers,
        comments: &InMemoryComments,
        request: WriteCommentRequest<'_>,
        at: OffsetDateTime,
    ) -> Result<CommentWritten, WriteCommentError> {
        let operator = InMemoryOperator::default();
        block_on(write_comment(members, comments, &operator, request, at))
    }

    /// Ana, who may write, sends [`TEXT`] to `sent_to` at [`NOW`].
    fn write(
        comments: &InMemoryComments,
        sent_to: SentTo,
    ) -> Result<CommentWritten, WriteCommentError> {
        send(&site(), comments, request(&ana(), sent_to), NOW)
    }

    /// Ana, who may write, sends `text` to `sent_to` at `at`.
    fn write_at(
        comments: &InMemoryComments,
        sent_to: SentTo,
        text: &str,
        at: OffsetDateTime,
    ) -> Result<CommentWritten, WriteCommentError> {
        let ana = ana();
        let request = WriteCommentRequest {
            text,
            ..request(&ana, sent_to)
        };
        send(&site(), comments, request, at)
    }

    const fn refused(refusal: NotWritten) -> Result<CommentWritten, WriteCommentError> {
        Err(WriteCommentError::NotWritten(refusal))
    }

    /// Asserts that a **Reply** sent to `number` is refused as `refusal` and nothing is stored.
    fn assert_reply_refused(comments: &InMemoryComments, number: i64, refusal: NotWritten) {
        let before = comments.comments();

        let refused = write(comments, SentTo::Comment(number));

        assert_eq!(refused, Err(WriteCommentError::NotWritten(refusal)));
        assert_eq!(comments.comments(), before);
    }

    #[test]
    fn a_comment_is_written_directly_under_a_post_of_either_kind() {
        for post in [PROBLEM, SOLUTION] {
            let comments = posts();

            let written = write(&comments, SentTo::Post(post));

            assert_eq!(
                written,
                Ok(CommentWritten::Stored(WrittenComment {
                    number: 1,
                    post,
                    reply: None
                }))
            );
            let stored = NewComment {
                id: Uuid::from_u128(7),
                text: CommentText::new(TEXT).unwrap(),
                written_at: NOW,
            };
            assert_eq!(
                comments.comments(),
                [KeptComment {
                    number: 1,
                    post,
                    hangs_under: None,
                    written: Some((stored, ana().id())),
                    state: Shown,
                    hide: None,
                }]
            );
        }
    }

    #[test]
    fn the_text_is_stored_cleaned() {
        let ana = ana();
        let comments = posts();
        let typed = WriteCommentRequest {
            text: "  Funciona.\r\n\r\n\r\n\r\nGracias. ",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        send(&site(), &comments, typed, NOW).unwrap();

        let (stored, _) = comments.comments()[0].written.clone().unwrap();
        assert_eq!(stored.text.as_str(), "Funciona.\n\nGracias.");
    }

    #[test]
    fn a_reply_hangs_under_the_comment_it_answers_on_that_comments_post() {
        for post in [PROBLEM, SOLUTION] {
            let comments = posts().with_comment(post, None, Shown);

            let written = write(&comments, SentTo::Comment(1));

            assert_eq!(
                written,
                Ok(CommentWritten::Stored(WrittenComment {
                    number: 2,
                    post,
                    reply: Some(ReplyPlace {
                        hangs_under: 1,
                        sent_to: 1
                    })
                }))
            );
            assert_eq!(comments.comments()[1].hangs_under, Some(1));
        }
    }

    #[test]
    fn a_reply_to_a_reply_hangs_under_the_comment_and_says_which_it_was_sent_to() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Shown);

        let written = write(&comments, SentTo::Comment(2)).unwrap();

        assert_eq!(
            written.comment().reply,
            Some(ReplyPlace {
                hangs_under: 1,
                sent_to: 2
            })
        );
        assert_eq!(comments.comments()[2].hangs_under, Some(1));
    }

    #[test]
    fn a_member_on_an_older_privacy_notice_is_refused_before_anything_else() {
        let ana = ana();
        let comments = InMemoryComments::default();
        let typed = WriteCommentRequest {
            consent_version: IN_FORCE + 1,
            text: "",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        let refused = send(&blocked_ana(), &comments, typed, NOW);

        assert_eq!(refused, Err(WriteCommentError::ConsentNotCurrent));
    }

    #[test]
    fn a_blocked_member_is_refused_before_the_text_is_judged() {
        let ana = ana();
        let comments = InMemoryComments::default();
        let typed = WriteCommentRequest {
            text: "",
            ..request(&ana, SentTo::Post(PROBLEM))
        };

        let refused = send(&blocked_ana(), &comments, typed, NOW);

        assert_eq!(refused, Err(WriteCommentError::Blocked));
    }

    #[test]
    fn a_broken_rule_of_the_text_is_refused_before_the_post_is_looked_for() {
        let ana = ana();
        let long = "a".repeat(2_001);
        for (text, error) in [
            (" \n ", CommentTextError::Blank),
            (long.as_str(), CommentTextError::TooLong),
        ] {
            let comments = InMemoryComments::default();
            let typed = WriteCommentRequest {
                text,
                ..request(&ana, SentTo::Post(PROBLEM))
            };

            let refused = send(&site(), &comments, typed, NOW);

            assert_eq!(refused, Err(WriteCommentError::Text(error)));
        }
    }

    #[test]
    fn a_post_that_is_not_there_or_is_hidden_takes_no_comment() {
        let comments = InMemoryComments::default().with_hidden_post(SOLUTION);

        let not_there = write(&comments, SentTo::Post(PROBLEM));
        let hidden = write(&comments, SentTo::Post(SOLUTION));

        assert_eq!(
            not_there,
            Err(WriteCommentError::NotWritten(NotWritten::NoPost))
        );
        assert_eq!(
            hidden,
            Err(WriteCommentError::NotWritten(NotWritten::HiddenPost))
        );
        assert_eq!(comments.comments(), []);
    }

    #[test]
    fn a_hidden_post_is_told_before_what_is_wrong_with_the_comment_answered() {
        let comments = InMemoryComments::default()
            .with_hidden_post(PROBLEM)
            .with_comment(PROBLEM, None, Hidden);

        assert_reply_refused(&comments, 1, NotWritten::HiddenPost);
    }

    #[test]
    fn a_number_no_comment_has_takes_no_reply() {
        assert_reply_refused(&posts(), 1, NotWritten::NoComment);
    }

    #[test]
    fn nobody_replies_under_a_hidden_comment_not_even_to_a_reply_in_view() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Hidden)
                .with_comment(PROBLEM, Some(1), Shown);

        assert_reply_refused(&comments, 1, NotWritten::HiddenComment);
        assert_reply_refused(&comments, 2, NotWritten::HiddenComment);
    }

    #[test]
    fn a_hidden_reply_takes_no_reply() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Hidden);

        assert_reply_refused(&comments, 2, NotWritten::HiddenComment);
    }

    #[test]
    fn under_a_placeholder_a_reply_answers_one_that_remains_and_never_the_placeholder() {
        let comments = posts()
            .with_comment(PROBLEM, None, Placeholder)
            .with_comment(PROBLEM, Some(1), Shown);

        assert_reply_refused(&comments, 1, NotWritten::NoComment);
        let written = write(&comments, SentTo::Comment(2)).unwrap();

        assert_eq!(
            written.comment().reply,
            Some(ReplyPlace {
                hangs_under: 1,
                sent_to: 2
            })
        );
    }

    #[test]
    fn the_hundredth_reply_is_written_and_the_next_refused_with_hidden_ones_counted() {
        assert_eq!(REPLIES_PER_COMMENT_MAX, 100);
        let mut comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Shown);
        for _ in 0..98 {
            comments = comments.with_comment(PROBLEM, Some(1), Hidden);
        }

        let hundredth = write_at(&comments, SentTo::Comment(1), "La última", NOW);

        assert!(hundredth.is_ok(), "{hundredth:?}");
        assert_reply_refused(&comments, 1, NotWritten::Full);
        // A Reply to a Reply hangs under the same Comment, so it counts there too.
        assert_reply_refused(&comments, 2, NotWritten::Full);
    }

    #[test]
    fn the_cap_is_each_comments_own_and_the_post_still_takes_comments() {
        let mut comments = posts()
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, None, Shown);
        for _ in 0..100 {
            comments = comments.with_comment(PROBLEM, Some(1), Shown);
        }

        assert!(write(&comments, SentTo::Comment(2)).is_ok());
        assert!(write(&comments, SentTo::Post(PROBLEM)).is_ok());
    }

    // The same Comment again.

    #[test]
    fn the_same_text_in_the_same_place_within_ten_minutes_leads_to_the_first() {
        let comments = posts().with_comment(SOLUTION, None, Shown);
        for sent_to in [SentTo::Post(PROBLEM), SentTo::Comment(1)] {
            let first = write(&comments, sent_to).unwrap().comment();
            let before = comments.comments();

            let again = NOW + REPEAT_WINDOW - Duration::seconds(1);
            let repeat = write_at(&comments, sent_to, &format!("  {TEXT}\r\n"), again);

            assert_eq!(repeat, Ok(CommentWritten::Repeat(first)));
            assert_eq!(comments.comments(), before);
        }
    }

    #[test]
    fn the_same_text_in_the_same_place_after_ten_minutes_is_refused_and_names_the_first() {
        let comments = posts().with_comment(SOLUTION, None, Shown);
        for sent_to in [SentTo::Post(PROBLEM), SentTo::Comment(1)] {
            let first = write(&comments, sent_to).unwrap().comment();
            let before = comments.comments();

            let duplicate = write_at(&comments, sent_to, TEXT, NOW + REPEAT_WINDOW);

            let earlier = EarlierComment {
                comment: first,
                written_at: NOW,
            };
            assert_eq!(duplicate, refused(NotWritten::AlreadyWritten(earlier)));
            assert_eq!(comments.comments(), before);
        }
    }

    #[test]
    fn the_hundredth_reply_sent_again_leads_to_the_first_and_later_is_refused_naming_it() {
        let mut comments = posts().with_comment(PROBLEM, None, Shown);
        for _ in 0..99 {
            comments = comments.with_comment(PROBLEM, Some(1), Shown);
        }
        let hundredth = write(&comments, SentTo::Comment(1)).unwrap().comment();
        let before = comments.comments();

        let repeat = write(&comments, SentTo::Comment(1));
        let duplicate = write_at(&comments, SentTo::Comment(1), TEXT, NOW + REPEAT_WINDOW);

        assert_eq!(repeat, Ok(CommentWritten::Repeat(hundredth)));
        let earlier = EarlierComment {
            comment: hundredth,
            written_at: NOW,
        };
        assert_eq!(duplicate, refused(NotWritten::AlreadyWritten(earlier)));
        assert_eq!(comments.comments(), before);
        comments.hide(1);
        assert_reply_refused(&comments, 1, NotWritten::HiddenComment);
    }

    #[test]
    fn a_hidden_comment_is_still_repeated() {
        let comments = posts();
        let first = write(&comments, SentTo::Post(PROBLEM)).unwrap().comment();
        comments.hide(first.number);

        let repeat = write(&comments, SentTo::Post(PROBLEM));

        assert_eq!(repeat, Ok(CommentWritten::Repeat(first)));
    }

    #[test]
    fn two_replies_with_one_text_under_one_comment_are_a_repeat_whichever_they_are_sent_to() {
        let comments =
            posts()
                .with_comment(PROBLEM, None, Shown)
                .with_comment(PROBLEM, Some(1), Shown);
        let first = write(&comments, SentTo::Comment(1)).unwrap().comment();

        let to_the_reply = write(&comments, SentTo::Comment(2)).unwrap();

        assert!(matches!(to_the_reply, CommentWritten::Repeat(_)));
        assert_eq!(to_the_reply.comment().number, first.number);
    }

    #[test]
    fn the_same_text_in_another_place_is_written() {
        let comments = posts()
            .with_comment(PROBLEM, None, Shown)
            .with_comment(PROBLEM, None, Shown);
        let places = [
            SentTo::Post(PROBLEM),
            SentTo::Post(SOLUTION),
            SentTo::Comment(1),
            SentTo::Comment(2),
        ];
        for (minutes, sent_to) in (0..).zip(places) {
            let written = write_at(&comments, sent_to, TEXT, NOW + Duration::minutes(minutes));

            assert!(
                matches!(written, Ok(CommentWritten::Stored(_))),
                "{sent_to:?}: {written:?}"
            );
        }
    }

    #[test]
    fn the_same_text_by_another_member_is_written() {
        let comments = posts();
        write(&comments, SentTo::Post(PROBLEM)).unwrap();
        let beto = member(2, "beto");

        let written = send(
            &site(),
            &comments,
            request(&beto, SentTo::Post(PROBLEM)),
            NOW,
        );

        assert!(
            matches!(written, Ok(CommentWritten::Stored(_))),
            "{written:?}"
        );
    }

    #[test]
    fn a_comment_that_takes_no_reply_is_told_before_a_repeat_and_a_repeat_before_a_cap() {
        let comments = posts().with_comment(PROBLEM, None, Shown);
        let reply = write(&comments, SentTo::Comment(1)).unwrap().comment();
        write_at(&comments, SentTo::Post(PROBLEM), "Otro", NOW).unwrap();

        // Two in this minute, so anything new would meet the cap.
        let repeat = write(&comments, SentTo::Comment(1));
        comments.hide(1);
        let under_a_hidden_one = write(&comments, SentTo::Comment(1));

        assert_eq!(repeat, Ok(CommentWritten::Repeat(reply)));
        assert_eq!(under_a_hidden_one, refused(NotWritten::HiddenComment));
    }

    // The caps. Their numbers are held where they are written, in `limits.rs`.

    #[test]
    fn the_third_in_a_minute_is_refused_whatever_the_first_two_were_and_became() {
        let comments = posts().with_comment(SOLUTION, None, Shown);
        write_at(&comments, SentTo::Post(PROBLEM), "Uno", NOW).unwrap();
        let reply = write_at(&comments, SentTo::Comment(1), "Dos", NOW).unwrap();
        let third = || write_at(&comments, SentTo::Post(SOLUTION), "Tres", NOW);
        let too_many = refused(NotWritten::CapReached(CapReached::PerMinute(
            Wait::Minutes(1),
        )));

        assert_eq!(third(), too_many);
        comments.hide(2);
        assert_eq!(third(), too_many);
        let remover = Remover::Poster(ana().id());
        block_on(remove_comment(
            &comments,
            reply.comment().number,
            remover,
            NOW,
        ))
        .unwrap();
        assert_eq!(third(), too_many);

        let a_minute_later = NOW + Duration::minutes(1);
        let sent = write_at(&comments, SentTo::Post(SOLUTION), "Tres", a_minute_later);
        assert!(sent.is_ok(), "{sent:?}");
    }

    #[test]
    fn a_member_is_held_to_ten_on_their_first_day_and_fifty_after_it() {
        for (start, most, reached) in [
            (NOW, 10, CapReached::FirstDay(Wait::Hours(24))),
            (
                NOW + Duration::days(1),
                50,
                CapReached::PerDay(Wait::Hours(24)),
            ),
        ] {
            let comments = posts();
            let send = |n: i64| {
                let at = start + Duration::seconds(31 * n);
                write_at(&comments, SentTo::Post(PROBLEM), &format!("{n}"), at)
            };
            for n in 0..most {
                assert!(send(n).is_ok(), "{n}");
            }

            assert_eq!(send(most), refused(NotWritten::CapReached(reached)));
        }
    }

    /// `count` other **Members** write one each at [`NOW`].
    fn others_write(comments: &InMemoryComments, count: u128) {
        for n in 0..count {
            let other = member(100 + n, &format!("vecina{n}"));
            let request = request(&other, SentTo::Post(PROBLEM));
            send(&InMemoryMembers::default(), comments, request, NOW).unwrap();
        }
    }

    #[test]
    fn the_comment_that_fills_a_site_wide_cap_is_stored_and_tells_the_operator_once() {
        let comments = posts();
        others_write(&comments, 199);
        let operator = InMemoryOperator::default();
        let (ana, beto) = (ana(), member(2, "beto"));
        let send = |member| {
            let request = request(member, SentTo::Post(SOLUTION));
            block_on(write_comment(&site(), &comments, &operator, request, NOW))
        };

        let fills = send(&ana);
        let next = send(&beto);

        let [hourly, _] = COMMENT_CAPS.site_wide().unwrap();
        let comment = WrittenComment {
            number: 200,
            post: SOLUTION,
            reply: None,
        };
        assert_eq!(
            fills,
            Ok(CommentWritten::StoredFillingSiteCap(comment, hourly))
        );
        let closed = CapReached::SiteWide(Wait::Hours(1));
        assert_eq!(next, refused(NotWritten::CapReached(closed)));
        assert_eq!(
            operator.told(),
            [OperatorEmail::CommentingCapFilled {
                number: 200,
                cap: hourly
            }]
        );
    }

    #[test]
    fn an_operator_who_cannot_be_told_changes_nothing() {
        let comments = posts();
        others_write(&comments, 199);
        let operator = InMemoryOperator::default();
        operator.fail();
        let ana = ana();
        let request = request(&ana, SentTo::Post(PROBLEM));

        let fills = block_on(write_comment(&site(), &comments, &operator, request, NOW));

        assert!(
            matches!(fills, Ok(CommentWritten::StoredFillingSiteCap(..))),
            "{fills:?}"
        );
        assert_eq!(comments.comments().len(), 200);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_writes_nothing() {
        let comments = posts().without_member(ana().id());

        let refused = write(&comments, SentTo::Post(PROBLEM));

        assert_eq!(
            refused,
            Err(WriteCommentError::NotWritten(NotWritten::NoMember))
        );
    }

    #[test]
    fn a_storage_that_fails_is_told_apart_from_a_refusal() {
        let comments = posts();
        comments.fail();

        let failed = write(&comments, SentTo::Post(PROBLEM));

        assert_eq!(failed, Err(WriteCommentError::Repository(RepositoryError)));
    }
}
