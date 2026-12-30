use domain::comments::application::CommentingState;
use domain::comments::{
    AnsweredComment, CommentState, StoredComment, TextPiece, ThreadOrder, text_pieces,
};
use domain::problems::{CapReached, PostKind, PostNumber};
use domain::text;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::comments::infrastructure::{
    CommentReadModel, HeldInPlace, OwnCommentReadModel, SingleCommentReadModel,
    ThreadCountReadModel, ThreadPlaceReadModel,
};
use crate::http::pagination::PageRequest;
use crate::http::posted_by::PostedByResponse;
use crate::http::wait::WaitResponse;
use crate::problems::PostTitleReadModel;

/// One page of the thread of a **Post**: the **Comments** under it, in `order`.
// Named `ThreadPage` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ThreadPage)]
pub struct ThreadPageResponse {
    /// The **Comments** directly under the **Post** that this page holds, and the lines in the
    /// place of one the person asking does not read, at most 20 in all, in `order`; empty when
    /// the thread is, and past its last page.
    pub comments: Vec<ThreadPlaceResponse>,
    /// The order they are read in, whichever value asked for it.
    pub order: ThreadOrderResponse,
    /// The page asked for, which may be past the last.
    #[schema(minimum = 1)]
    pub page: u32,
    /// How many pages the thread has for the person asking, and so which one is the last. A thread
    /// with no **Comments** has one, which is empty.
    #[schema(minimum = 1)]
    pub total_pages: i64,
    /// How many **Comments** the thread holds across every page, **Replies** included, as everyone
    /// sees it: neither a **Hidden** one, to its own **Member** either, nor the place of a removed
    /// one.
    #[schema(minimum = 0)]
    pub comment_count: i64,
    /// Whether the **Member** asking may write a **Comment** or a **Reply** now; null when nobody is
    /// logged in. It says nothing of the **Post**: under a **Hidden** one nobody writes.
    #[schema(required = true)]
    pub commenting: Option<CommentingStateResponse>,
}

/// The order of a thread: that of the **Comments** directly under its **Post**. **Replies** read oldest
/// first in either.
// Named `ThreadOrder` in the API contract, whose values are the names the domain crate reads.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ThreadOrder)]
pub enum ThreadOrderResponse {
    /// Most **Votes** first, equal counts oldest first.
    #[serde(rename = "votos")]
    MostVoted,
    /// Newest first.
    #[serde(rename = "recientes")]
    Newest,
}

impl From<ThreadOrder> for ThreadOrderResponse {
    fn from(order: ThreadOrder) -> Self {
        match order {
            ThreadOrder::MostVoted => Self::MostVoted,
            ThreadOrder::Newest => Self::Newest,
        }
    }
}

/// Whether the **Member** asking may write a **Comment** now, so the thread tells them before they
/// write. Both fields are null when they may. The cap by the minute is judged only when one is sent,
/// so it is never said here.
// Named `CommentingState` in the API contract, as the use case's answer is named in the domain.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = CommentingState)]
pub struct CommentingStateResponse {
    /// Why one would be refused now, or null when it would not.
    #[schema(required = true)]
    pub refusal: Option<CommentingRefusalResponse>,
    /// How long until one more fits, for a cap; null otherwise.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl From<CommentingState> for CommentingStateResponse {
    fn from(state: CommentingState) -> Self {
        let (refusal, wait) = match state {
            // The use case never answers the cap by the minute, which closes no form.
            CommentingState::Open | CommentingState::CapReached(CapReached::PerMinute(_)) => {
                (None, None)
            }
            CommentingState::ConsentNotCurrent => {
                (Some(CommentingRefusalResponse::ConsentNotCurrent), None)
            }
            CommentingState::Blocked => (Some(CommentingRefusalResponse::Blocked), None),
            CommentingState::CapReached(CapReached::SiteWide(wait)) => {
                (Some(CommentingRefusalResponse::SiteWide), Some(wait))
            }
            CommentingState::CapReached(CapReached::FirstDay(wait)) => {
                (Some(CommentingRefusalResponse::FirstDay), Some(wait))
            }
            CommentingState::CapReached(CapReached::PerDay(wait)) => {
                (Some(CommentingRefusalResponse::PerDay), Some(wait))
            }
        };
        Self {
            refusal,
            wait: wait.map(WaitResponse::from),
        }
    }
}

/// Why a **Comment** would be refused now, whatever it says and wherever it goes: an older consent
/// before a block, a block before any cap, and a cap of the whole site before the **Member's**.
// Named `CommentingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = CommentingRefusal)]
pub enum CommentingRefusalResponse {
    /// The **Member's** consent is to an older **Privacy notice**: they must accept the one in force
    /// first.
    ConsentNotCurrent,
    /// The **Member** is **Blocked**, and may write to the **Operator** if they think it a mistake.
    Blocked,
    /// The whole site took 200 in the last hour or 600 in the last day: commenting is closed for
    /// everyone.
    SiteWide,
    /// The **Member**, within 24 hours of consenting, wrote 10 in the last day.
    FirstDay,
    /// The **Member** wrote 50 in the last day.
    PerDay,
}

impl ThreadPageResponse {
    /// The page `request` asked for, in `order`, of the thread of a **Post** that `post_posted_by` posted, to a
    /// reader who may write as `commenting` says, or who is nobody.
    pub fn new(
        request: PageRequest,
        order: ThreadOrder,
        places: Vec<ThreadPlaceReadModel>,
        count: &ThreadCountReadModel,
        post_posted_by: Option<&str>,
        commenting: Option<CommentingState>,
    ) -> Self {
        Self {
            comments: places
                .into_iter()
                .map(|place| ThreadPlaceResponse::new(place, post_posted_by))
                .collect(),
            order: order.into(),
            page: request.page,
            total_pages: count.pages_of(request.limit()),
            comment_count: count.comment_count,
            commenting: commenting.map(CommentingStateResponse::from),
        }
    }
}

/// One place on a page of a thread, directly under the **Post**, by what stands there.
// Named `ThreadPlace` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[schema(as = ThreadPlace)]
pub enum ThreadPlaceResponse {
    /// A **Comment**.
    Comment(ThreadCommentResponse),
    /// The line that says a **Comment** was removed, while a **Reply** under it is in view.
    Removed(RemovedCommentResponse),
    /// The line that says a **Comment** is not available, to everyone but its own **Member**: it is
    /// **Hidden**, and a **Reply** under it is in view.
    Unavailable(UnavailableCommentResponse),
}

impl ThreadPlaceResponse {
    fn new(place: ThreadPlaceReadModel, post_posted_by: Option<&str>) -> Self {
        let takes_replies = takes_replies(&place);
        let replies = place
            .replies
            .into_iter()
            .map(|reply| CommentResponse::new(reply, post_posted_by))
            .collect();
        match place.held {
            HeldInPlace::Comment(comment) => Self::Comment(ThreadCommentResponse {
                comment: CommentResponse::new(comment, post_posted_by),
                takes_replies,
                replies,
            }),
            HeldInPlace::Removed => Self::Removed(RemovedCommentResponse {
                number: place.number,
                takes_replies,
                replies,
            }),
            HeldInPlace::Unavailable => Self::Unavailable(UnavailableCommentResponse {
                number: place.number,
                replies,
            }),
        }
    }
}

/// A **Comment** directly under a **Post**, with its **Replies**.
// Named `ThreadComment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ThreadComment)]
pub struct ThreadCommentResponse {
    #[serde(flatten)]
    pub comment: CommentResponse,
    /// Whether one more **Reply** fits under it, sent to it or to one of its **Replies**: false
    /// once it has 100, those the thread leaves out counted too, and while it is **Hidden**. It says
    /// nothing of the reader, nor of a **Hidden** **Post**, under which nobody writes. One of its
    /// **Replies** that is **Hidden** takes none itself.
    pub takes_replies: bool,
    /// Every one of its **Replies** that the person asking reads, oldest first.
    pub replies: Vec<CommentResponse>,
}

/// What stands in the place of a removed **Comment**: nothing of what it said, of who posted it nor
/// of when, with the **Replies** that stay.
// Named `RemovedComment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = RemovedComment)]
pub struct RemovedCommentResponse {
    /// The number the **Comment** had, which reads none any more.
    #[schema(minimum = 1)]
    pub number: i64,
    /// Whether one more **Reply** fits under it, sent to one of its **Replies** that is not
    /// **Hidden**, as `ThreadComment` says it.
    pub takes_replies: bool,
    /// Every one of its **Replies** that the person asking reads, oldest first, at least one.
    pub replies: Vec<CommentResponse>,
}

/// What stands in the place of a **Hidden** **Comment** for everyone but its own **Member**: nothing
/// of what it says, of who posted it nor of when, with the **Replies** in view under it. Nobody
/// writes one more there.
// Named `UnavailableComment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = UnavailableComment)]
pub struct UnavailableCommentResponse {
    /// The number of the **Comment**, which reads none to the person asking.
    #[schema(minimum = 1)]
    pub number: i64,
    /// Every one of its **Replies** that the person asking reads, oldest first, at least one.
    pub replies: Vec<CommentResponse>,
}

/// Whether one more **Reply** may hang at `place`: the rule is the `domain` crate's, which judges
/// one again when it is written. Under a placeholder it is sent to a **Reply** that remains, and is
/// not **Hidden**.
fn takes_replies(place: &ThreadPlaceReadModel) -> bool {
    let stored = |number, state| StoredComment { number, state };
    let state = match &place.held {
        HeldInPlace::Comment(comment) if !comment.hidden => CommentState::Shown,
        HeldInPlace::Comment(_) | HeldInPlace::Unavailable => CommentState::Hidden,
        HeldInPlace::Removed => CommentState::Placeholder,
    };
    let there = stored(place.number, state);
    let remaining = place.replies.iter().find(|reply| !reply.hidden);
    let answered = match (state, remaining) {
        (CommentState::Placeholder, Some(reply)) => AnsweredComment {
            comment: stored(reply.number, CommentState::Shown),
            above: Some(there),
        },
        _ => AnsweredComment {
            comment: there,
            above: None,
        },
    };
    answered
        .judge(usize::try_from(place.stored_replies).unwrap_or(usize::MAX))
        .is_ok()
}

/// A **Comment**, a **Reply** or not, as who may read it does: anyone, or its own **Member** alone
/// while it is **Hidden**.
// Named `Comment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Comment)]
pub struct CommentResponse {
    /// Its public number, from 1, never given to another **Comment** of the site.
    #[schema(minimum = 1)]
    pub number: i64,
    /// The **Member** it was **posted by**; null once they left the site.
    #[schema(required = true)]
    pub posted_by: Option<PostedByResponse>,
    /// The key of that **Member's** **Avatar**, which `/api/v1/avatars/<key>.jpg` serves: 32
    /// lowercase hexadecimal digits; null when they have none, and once they left the site.
    #[schema(required = true)]
    pub avatar_key: Option<String>,
    /// Whether that **Member** is the one the **Post** was **posted by**; false once they left
    /// the site.
    pub by_the_poster: bool,
    /// Whether the person asking is that **Member**; false when nobody is logged in. Only its own
    /// **Member** edits it, while neither it nor its **Post** is **Hidden**, and removes it, always.
    pub posted_by_me: bool,
    /// When it was written. RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
    /// When its **Member** last edited it, or null when they never did. RFC 3339.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub edited_at: Option<OffsetDateTime>,
    /// Whether it is **Hidden**: true only to the **Member** it was **posted by**, since nobody else
    /// is sent one.
    pub hidden: bool,
    /// How many **Votes** it holds, from 0, a **Blocked** **Member's** included; null, and not 0,
    /// while it or its **Post** is **Hidden**, when nobody votes for it and no count is shown.
    #[schema(required = true, minimum = 0)]
    pub votes: Option<i64>,
    /// Whether the logged-in **Member** asking holds one of its **Votes**; false when nobody is
    /// logged in, and whenever `votes` is null.
    pub voted_by_me: bool,
    /// Its text split into pieces, in order: put together they are the text exactly, its line
    /// breaks included.
    pub text: Vec<TextPieceResponse>,
}

impl CommentResponse {
    fn new(comment: CommentReadModel, post_posted_by: Option<&str>) -> Self {
        Self {
            number: comment.number,
            // A Username is one Member's, and two posts by nobody are not by the same person.
            by_the_poster: comment.posted_by.is_some()
                && comment.posted_by.as_deref() == post_posted_by,
            posted_by: comment.posted_by.map(PostedByResponse::from),
            avatar_key: comment.avatar_key,
            posted_by_me: comment.posted_by_reader,
            written_at: comment.written_at,
            edited_at: comment.edited_at,
            hidden: comment.hidden,
            votes: comment.votes.as_ref().map(|votes| votes.votes),
            voted_by_me: comment.votes.is_some_and(|votes| votes.voted_by_reader),
            text: pieces_of(&comment.text),
        }
    }
}

/// One **Comment**, a **Reply** or not, read by its number: where it is read, and its text.
// Named `SingleComment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SingleComment)]
pub struct SingleCommentResponse {
    /// The **Post** it is under.
    pub post: CommentedPostResponse,
    /// The page of that **Post's** thread, in its default order, that holds it for the reader asking; a
    /// **Reply's** is that of the **Comment** it hangs under. It can change, so it is worked out each time.
    #[schema(minimum = 1)]
    pub page: i64,
    /// How many **Votes** are stored on it, from 0, which go when it is removed: while it or its
    /// **Post** is **Hidden** too. Null to anyone but the logged-in **Member** it was **posted by**.
    #[schema(required = true, minimum = 0)]
    pub stored_votes: Option<i64>,
    /// Its text split into pieces, as `Comment` carries it.
    pub text: Vec<TextPieceResponse>,
}

impl SingleCommentResponse {
    /// `comment`, on the page `page` of the thread of `post`, with its `stored_votes` when its own
    /// **Member** asks.
    pub fn new(
        comment: &SingleCommentReadModel,
        post: CommentedPostResponse,
        page: i64,
        stored_votes: Option<i64>,
    ) -> Self {
        Self {
            post,
            page,
            stored_votes,
            text: pieces_of(&comment.text),
        }
    }
}

/// The **Post** a **Comment** is under: its kind, and what its address is built from.
// Named `CommentedPost` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = CommentedPost)]
pub struct CommentedPostResponse {
    pub kind: PostKindResponse,
    /// Its public number among the **Posts** of its kind, from 1 (ADR 0018).
    #[schema(minimum = 1)]
    pub number: i64,
    /// The decorative part of its address, as `Problem` and `Solution` carry it.
    pub slug: String,
}

impl CommentedPostResponse {
    /// `post`, whose title, or name when it is a **Solution**, is `title`.
    pub fn new(post: PostNumber, title: &str) -> Self {
        Self {
            kind: post.kind.into(),
            number: post.number,
            slug: text::slug(title),
        }
    }
}

/// A **Comment**, a **Reply** or not, as the **Member** it was **posted by** finds it on their own list.
// Named `OwnComment` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = OwnComment)]
pub struct OwnCommentResponse {
    /// Its public number, from 1.
    #[schema(minimum = 1)]
    pub number: i64,
    /// The **Post** it is under; null while that is **Hidden** and somebody else posted it. The
    /// **Member** may still remove the **Comment** then, and not edit it.
    #[schema(required = true)]
    pub post: Option<OwnCommentPostResponse>,
    /// When it was written. RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
    /// Whether it is **Hidden** itself, whatever its **Post** is: its **Member** may remove it, and
    /// not edit it.
    pub hidden: bool,
    /// How many **Replies** under it the **Member** reads, from 0, which stay when it is removed.
    #[schema(minimum = 0)]
    pub reply_count: i64,
    /// Its text split into pieces, as `Comment` carries it.
    pub text: Vec<TextPieceResponse>,
}

impl OwnCommentResponse {
    /// `comment`, under `post` when its **Member** sees that.
    pub fn new(comment: &OwnCommentReadModel, post: Option<&PostTitleReadModel>) -> Self {
        let kind = comment.post.kind;
        Self {
            number: comment.number,
            post: post.map(|post| OwnCommentPostResponse::new(kind, post)),
            written_at: comment.written_at,
            hidden: comment.hidden,
            reply_count: comment.reply_count,
            text: pieces_of(&comment.text),
        }
    }
}

/// One of a **Member's** own **Comments**, as their list has it, with what the page that confirms
/// removing it says besides.
// Named `OwnCommentToRemove` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = OwnCommentToRemove)]
pub struct OwnCommentToRemoveResponse {
    #[serde(flatten)]
    pub comment: OwnCommentResponse,
    /// How many **Votes** are stored on it, from 0, which go when it is removed: while it or its
    /// **Post** is **Hidden** too.
    #[schema(minimum = 0)]
    pub stored_votes: i64,
}

/// The **Post** one of a **Member's** own **Comments** is under, which they see.
// Named `OwnCommentPost` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = OwnCommentPost)]
pub struct OwnCommentPostResponse {
    #[serde(flatten)]
    pub post: CommentedPostResponse,
    /// The title of the **Problem** or the name of the **Solution**.
    pub title: String,
    /// Whether it is **Hidden**: true only when the **Member** posted it too.
    pub hidden: bool,
}

impl OwnCommentPostResponse {
    fn new(kind: PostKind, post: &PostTitleReadModel) -> Self {
        let number = post.number;
        Self {
            post: CommentedPostResponse::new(PostNumber { kind, number }, &post.title),
            title: post.title.clone(),
            hidden: post.hidden,
        }
    }
}

/// Which kind of **Post** a **Comment** is under.
// Named `PostKind` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PostKind)]
pub enum PostKindResponse {
    Problem,
    Solution,
}

impl From<PostKind> for PostKindResponse {
    fn from(kind: PostKind) -> Self {
        match kind {
            PostKind::Problem => Self::Problem,
            PostKind::Solution => Self::Solution,
        }
    }
}

/// The stored text of a **Comment** as the site shows it, split by the `domain` crate's rule.
fn pieces_of(text: &str) -> Vec<TextPieceResponse> {
    text_pieces(text)
        .into_iter()
        .map(TextPieceResponse::from)
        .collect()
}

/// A stretch of the text of a **Comment**, by how the site shows it.
// Named `TextPiece` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[schema(as = TextPiece)]
pub enum TextPieceResponse {
    /// Text shown as it is.
    Plain { text: String },
    /// An `http://` or `https://` address, shown as it is and leading to itself.
    Link { text: String },
}

impl From<TextPiece<'_>> for TextPieceResponse {
    fn from(piece: TextPiece<'_>) -> Self {
        match piece {
            TextPiece::Plain(text) => Self::Plain {
                text: text.to_owned(),
            },
            TextPiece::Link(text) => Self::Link {
                text: text.to_owned(),
            },
        }
    }
}
