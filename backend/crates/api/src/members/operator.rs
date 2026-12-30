use domain::members::application::{
    BlockMemberError, HiddenWithBlock, OperatorEmail, OperatorEmailSender as _, SenderError,
    UnblockLoginError, UnblockMemberError, block_member, block_member_hiding_posts, leave_the_site,
    reapply_leave, remove_avatar, unblock_login, unblock_member,
};
use domain::members::{CommentsOnLeaving, EmailAddress, MemberId, Username};
use domain::problems::application::{RemoveVotesError, RemovedVotes, remove_votes};
use domain::reports::ReportReason;
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::infrastructure::{
    BlockListKey, ListedDeparture, PgMemberRepository, SenderAdapter,
    departures_that_hold_a_member_id, member_with_username,
};
use crate::images::StoreAdapter;
use crate::operator_arguments::{NotADate, date_given, reason_names};
use crate::problems::PgVoteRepository;

/// The Operator's command could not finish. What failed is already in the log. The one thing
/// the command was doing did not happen: a **Member** who was leaving is as they were, and a
/// leave that was being applied again is not applied.
#[derive(Debug, thiserror::Error)]
#[error("the Operator's command could not finish")]
pub struct OperatorCommandError;

/// Sends the fixed test email to the **Operator** by the route a **Report** and the cap
/// warnings take, so a maintainer can prove the sending policy, the addresses and the mailbox
/// before anything else uses it (spec #202).
///
/// # Errors
///
/// [`SenderError`] when the sender refused the email; why is already in the log.
pub async fn send_operator_email_test(sender: &SenderAdapter) -> Result<(), SenderError> {
    sender.tell_operator(&OperatorEmail::Test).await
}

/// The **Member** known by `username` leaves the site now, for the Operator, who was asked
/// by email by a Member who can no longer log in (ADR 0017). It runs the use case the
/// "Sí, dejar el sitio" button runs, so the erasure is the same.
///
/// The name is read as the site reads one, on its folded form, so the Operator need not
/// match its capitals or accents. Answers the id the Member had, which is what the
/// Operator's log of the request keeps, or `None` when `username` is no Member's. A
/// **Blocked** **Login** of theirs joins the block list, hashed under `block_list_key`, and
/// the object of their **Avatar** is deleted from `store`. Their **Comments** stay or go as
/// `comments` says (`--remove-comments`), as the box of the page does.
///
/// # Errors
///
/// [`OperatorCommandError`] when the database refused.
pub async fn leave_by_username(
    pool: &PgPool,
    store: &StoreAdapter,
    block_list_key: &BlockListKey,
    username: &str,
    comments: CommentsOnLeaving,
) -> Result<Option<MemberId>, OperatorCommandError> {
    let Some(member_id) = member_known_as(pool, username).await? else {
        return Ok(None);
    };
    let members = PgMemberRepository::new(pool, block_list_key);
    let left = leave_the_site(
        &members,
        store,
        member_id,
        comments,
        OffsetDateTime::now_utc(),
    )
    .await
    .map_err(|_| OperatorCommandError)?;
    Ok(left.then_some(member_id))
}

/// The **Member** known by `username`, read as the site reads one, on its folded form, so
/// the maintainer need not match its capitals or accents; `None` when it is no Member's.
async fn member_known_as(
    pool: &PgPool,
    username: &str,
) -> Result<Option<MemberId>, OperatorCommandError> {
    // Not `Username::new`: a Member's name must still be found if a rule tightened or a list
    // grew after they picked it.
    let username = Username::from_storage(username.to_owned());
    member_with_username(pool, &username)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the Member with that Username");
            OperatorCommandError
        })
}

/// What `backend member block` was given cannot be read. The command reads it before it
/// connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnreadableMemberCommand {
    /// `--reason` was not one of the four reasons.
    #[error("`{0}` is not a reason to block a Member; give one of {reasons}", reasons = reason_names())]
    UnknownReason(String),
    /// `--until` was not a date written as `YYYY-MM-DD`.
    #[error(transparent)]
    NotADate(#[from] NotADate),
    /// `--email` of `backend login unblock` was not an address a **Login code** could have
    /// been sent to, so it cannot be a **Login**.
    #[error("`{0}` is not an email address; give the address the person logged in with")]
    NotAnEmailAddress(String),
}

/// What `backend member block --username <name> --reason <category> [--until <date>]
/// [--hide-posts]` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberToBlock {
    username: String,
    reason: ReportReason,
    until: Option<Date>,
    hide_posts: bool,
}

impl MemberToBlock {
    /// Reads what the command was given: the **Username**, one of the four reasons by the
    /// name a **Report** gives it, and the date the block lasts until, if any, written as
    /// `YYYY-MM-DD`. What the **Member** posted is left as it is, unless
    /// [`Self::hiding_posts`] says otherwise.
    ///
    /// # Errors
    ///
    /// [`UnreadableMemberCommand`] names the first of the reason and the date it cannot read.
    pub fn read(
        username: &str,
        reason: &str,
        until: Option<&str>,
    ) -> Result<Self, UnreadableMemberCommand> {
        let reason = ReportReason::from_name(reason)
            .ok_or_else(|| UnreadableMemberCommand::UnknownReason(reason.to_owned()))?;
        let until = until.map(date_given).transpose()?;
        Ok(Self {
            username: username.to_owned(),
            reason,
            until,
            hide_posts: false,
        })
    }

    /// The same block, which also hides every **Problem**, every **Solution** and every
    /// **Comment** the **Member** posted (`--hide-posts`).
    #[must_use]
    pub fn hiding_posts(mut self) -> Self {
        self.hide_posts = true;
        self
    }
}

/// Why `backend member block`, `backend member unblock`, `backend member remove-votes` or
/// `backend member remove-avatar` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemberCommandError {
    /// No **Member** has the **Username**, in any capitals or accents.
    #[error("no Member has that Username; nothing changed")]
    NoMember,
    /// The block was to last until a day that has already begun, in UTC.
    #[error("{0} has already begun in UTC; give a later date; nothing changed")]
    UntilHasPassed(Date),
    /// The **Member** was not **Blocked**.
    #[error("that Member is not Blocked; nothing changed")]
    NotBlocked,
    /// The **Member** has no **Avatar**: they never set one, removed it, or it was removed
    /// already.
    #[error("that Member has no Avatar; nothing changed")]
    NoAvatar,
    /// The **Member** may write, so their **Votes** are not removed: they are not **Blocked**
    /// now, or their block has lapsed and the hourly cleanup has not lifted it yet.
    #[error(
        "that Member may write, as they are not Blocked now; block them first with \
         `backend member block`; nothing changed"
    )]
    MayWrite,
    /// The block list holds no entry for the address: nobody left the site while **Blocked**
    /// with it as their **Login**, their block lapsed, or they came back as a **Member**.
    #[error(
        "the block list holds no entry for that address; nothing changed (a Member who has not \
         left is unblocked with `backend member unblock`)"
    )]
    NotListed,
    /// The database refused; why is already in the log, and the **Member** is as they were.
    #[error("the database refused; the Member is as they were")]
    Failed,
}

impl From<OperatorCommandError> for MemberCommandError {
    fn from(_: OperatorCommandError) -> Self {
        Self::Failed
    }
}

/// Blocks every **Login** of the **Member** `member.username` names, now, so they may no
/// longer write (ADR 0020): until the start of the day given, in UTC, or for a year. Blocking
/// a **Blocked** Member again renews the block with the new reason and date.
///
/// With `--hide-posts`, every **Problem**, every **Solution** and every **Comment** the Member
/// posted, **Replies** included, is **Hidden** in the same transaction, for the block's reason
/// and with no note; one already Hidden keeps its own. Either the block and every hide are
/// recorded, or nothing is. Unblocking shows none of them again. What the Member said that other
/// people's Solutions address stays, and so do the Replies other Members wrote under their
/// Comments. Answers how many of each it hid, when it was asked to.
///
/// It ends no session, and the Member still logs in, reads, sends a **Report** and leaves the
/// site.
///
/// It logs the Member's id, the reason and when the block lapses, and never the name, as the
/// other commands on a Member do; with `--hide-posts`, also how many **Problems**,
/// **Solutions** and **Comments** it hid. A refusal is logged by the binary with the error alone.
///
/// # Errors
///
/// [`MemberCommandError`] when no **Member** has the **Username**, the date has already
/// begun, or the database refused.
pub async fn block_by_username(
    pool: &PgPool,
    block_list_key: &BlockListKey,
    member: &MemberToBlock,
) -> Result<Option<HiddenWithBlock>, MemberCommandError> {
    let member_id = member_known_as(pool, &member.username)
        .await?
        .ok_or(MemberCommandError::NoMember)?;
    let until = member.until.map(|day| day.midnight().assume_utc());
    let members = PgMemberRepository::new(pool, block_list_key);
    let now = OffsetDateTime::now_utc();
    let blocked = if member.hide_posts {
        block_member_hiding_posts(&members, member_id, member.reason, until, now)
            .await
            .map(|recorded| (recorded.block, Some(recorded.hidden)))
    } else {
        block_member(&members, member_id, member.reason, until, now)
            .await
            .map(|block| (block, None))
    };
    let (block, hidden) = blocked.map_err(|error| match error {
        BlockMemberError::UntilHasPassed => {
            MemberCommandError::UntilHasPassed(member.until.unwrap_or(now.date()))
        }
        BlockMemberError::NoMember => MemberCommandError::NoMember,
        BlockMemberError::Repository(_) => MemberCommandError::Failed,
    })?;
    tracing::info!(
        %member_id,
        reason = member.reason.name(),
        until = %block.until(),
        problems_hidden = hidden.map(|hidden| hidden.problems),
        solutions_hidden = hidden.map(|hidden| hidden.solutions),
        comments_hidden = hidden.map(|hidden| hidden.comments),
        "the Member is Blocked"
    );
    Ok(hidden)
}

/// Lifts the block of the **Member** known by `username`, in any capitals or accents, so a
/// mistake costs nothing (spec #202). Answers the id the Member has, for the log.
///
/// A post or a **Comment** the block hid stays **Hidden**: a maintainer shows each one that
/// deserves it with `backend problem unhide`, `backend solution unhide` or
/// `backend comment unhide`.
///
/// # Errors
///
/// [`MemberCommandError`] when no **Member** has the **Username**, they are not **Blocked**,
/// or the database refused.
pub async fn unblock_by_username(
    pool: &PgPool,
    block_list_key: &BlockListKey,
    username: &str,
) -> Result<MemberId, MemberCommandError> {
    let member_id = member_known_as(pool, username)
        .await?
        .ok_or(MemberCommandError::NoMember)?;
    unblock_member(&PgMemberRepository::new(pool, block_list_key), member_id)
        .await
        .map_err(|error| match error {
            UnblockMemberError::NotBlocked => MemberCommandError::NotBlocked,
            UnblockMemberError::Repository(_) => MemberCommandError::Failed,
        })?;
    Ok(member_id)
}

/// Removes every **Vote** of the **Member** known by `username`, in any capitals or accents,
/// on every **Problem**, every **Solution** and every **Comment**, **Hidden** ones included, in one
/// transaction: what a maintainer runs on a **Blocked** Member whose Votes were the abuse (specs
/// #237, #402 and #516). Answers how many were removed on each, 0 when they held none.
///
/// It refuses a Member who may write, so a mistyped **Username** cannot erase an honest
/// Member's Votes: a maintainer blocks first, then removes. A command of its own rather than
/// an option of `backend member block`, since blocking again would renew the block.
///
/// It logs the Member's id and how many Votes were removed, `votes_removed` on Problems,
/// `solution_votes_removed` on Solutions and `comment_votes_removed` on Comments, and never the
/// name, as the other commands on a Member do; a refusal is logged by the binary with the error
/// alone.
///
/// # Errors
///
/// [`MemberCommandError`] when no **Member** has the **Username**, they may write, or the
/// database refused.
pub async fn remove_votes_by_username(
    pool: &PgPool,
    block_list_key: &BlockListKey,
    username: &str,
) -> Result<RemovedVotes, MemberCommandError> {
    let member_id = member_known_as(pool, username)
        .await?
        .ok_or(MemberCommandError::NoMember)?;
    let members = PgMemberRepository::new(pool, block_list_key);
    let votes = PgVoteRepository::new(pool);
    let removed = remove_votes(&members, &votes, member_id, OffsetDateTime::now_utc())
        .await
        .map_err(|error| match error {
            RemoveVotesError::MayWrite => MemberCommandError::MayWrite,
            RemoveVotesError::Repository(_) => MemberCommandError::Failed,
        })?;
    let RemovedVotes {
        on_problems,
        on_solutions,
        on_comments,
    } = removed;
    if on_problems + on_solutions + on_comments == 0 {
        tracing::info!(
            %member_id,
            votes_removed = on_problems,
            solution_votes_removed = on_solutions,
            comment_votes_removed = on_comments,
            "the Member held no Votes; nothing changed"
        );
    } else {
        tracing::info!(
            %member_id,
            votes_removed = on_problems,
            solution_votes_removed = on_solutions,
            comment_votes_removed = on_comments,
            "the Member's Votes are removed"
        );
    }
    Ok(removed)
}

/// Removes the **Avatar** of the **Member** known by `username` now, for a maintainer
/// answering a **Report** of a bad one sent by email (spec #281). It runs the use case the
/// "Quitar la foto" button runs: the key is cleared from their row, then its object is deleted
/// from `store`; a store that fails leaves it to the hourly cleanup.
///
/// It logs the Member's id, and never the name nor the key, as the other commands on a Member
/// do; a refusal is logged by the binary with the error alone.
///
/// # Errors
///
/// [`MemberCommandError`] when no **Member** has the **Username**, they have no **Avatar**, or
/// the database refused.
pub async fn remove_avatar_by_username(
    pool: &PgPool,
    store: &StoreAdapter,
    block_list_key: &BlockListKey,
    username: &str,
) -> Result<MemberId, MemberCommandError> {
    let member_id = member_known_as(pool, username)
        .await?
        .ok_or(MemberCommandError::NoMember)?;
    let members = PgMemberRepository::new(pool, block_list_key);
    let removed = remove_avatar(&members, store, member_id)
        .await
        .map_err(|_| MemberCommandError::Failed)?;
    if !removed {
        return Err(MemberCommandError::NoAvatar);
    }
    tracing::info!(%member_id, "a maintainer removed a Member's Avatar");
    Ok(member_id)
}

/// What `backend login unblock --email <address>` asks for: the email **Login** of someone
/// who left the site while **Blocked**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginToUnblock(EmailAddress);

impl LoginToUnblock {
    /// Reads the address the command was given, as a **Login** keeps it: trimmed and
    /// lowercased, so the maintainer need not match its capitals.
    ///
    /// # Errors
    ///
    /// [`UnreadableMemberCommand::NotAnEmailAddress`] when no **Login code** could ever have
    /// been sent to it.
    pub fn read(email: &str) -> Result<Self, UnreadableMemberCommand> {
        EmailAddress::new(email)
            .map(Self)
            .map_err(|_| UnreadableMemberCommand::NotAnEmailAddress(email.to_owned()))
    }
}

/// Takes the **Login** of someone who left the site while **Blocked** off the block list, by
/// hashing its address under `block_list_key`, so a mistake costs nothing once there is no
/// **Username** to name them by (spec #202). Someone who comes back through it is then not
/// Blocked.
///
/// # Errors
///
/// [`MemberCommandError::NotListed`] when the list holds no entry for the address, or
/// [`MemberCommandError::Failed`] when the database refused.
pub async fn unblock_login_by_email(
    pool: &PgPool,
    block_list_key: &BlockListKey,
    login: &LoginToUnblock,
) -> Result<(), MemberCommandError> {
    unblock_login(&PgMemberRepository::new(pool, block_list_key), &login.0)
        .await
        .map_err(|error| match error {
            UnblockLoginError::NotListed => MemberCommandError::NotListed,
            UnblockLoginError::Repository(_) => MemberCommandError::Failed,
        })
}

/// The third word of a line of the departures list, when the leave removed the **Member's**
/// **Comments**.
const COMMENTS_REMOVED: &str = "comments";

/// The departures list: every departure that still holds the id the **Member** had, one per
/// line as `<Member id> <when they left, RFC 3339>`, and then `comments` when they had their
/// **Comments** removed, from the earliest to the latest.
///
/// The Operator saves it before restoring a database backup, and hands it to
/// [`reapply_leaves`] afterwards (ADR 0017). It is read from the database that is about to be
/// replaced, since the backup holds no record of the leaves made after it was taken.
///
/// # Errors
///
/// [`OperatorCommandError`] when the database refused.
pub async fn list_departures(pool: &PgPool) -> Result<String, OperatorCommandError> {
    let departures = departures_that_hold_a_member_id(pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot read the departures");
            OperatorCommandError
        })?;
    let mut list = String::new();
    for departure in departures {
        let departed_at = departure.departed_at.format(&Rfc3339).map_err(|error| {
            tracing::error!(%error, "cannot write when a Member left");
            OperatorCommandError
        })?;
        list.push_str(&format!("{} {departed_at}", departure.member_id));
        if departure.comments.are_removed() {
            list.push(' ');
            list.push_str(COMMENTS_REMOVED);
        }
        list.push('\n');
    }
    Ok(list)
}

/// What [`reapply_leaves`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeavesReapplied {
    /// How many departures the list held.
    pub listed: usize,
    /// How many of them named a **Member** the restored backup had brought back, who is
    /// erased again.
    pub erased_again: usize,
}

/// Why [`reapply_leaves`] could not finish.
#[derive(Debug, thiserror::Error)]
pub enum ReapplyLeavesError {
    /// A line of the departures list is not a **Member** id, a space and an RFC 3339 time, with
    /// or without a space and `comments` after them. Nothing changed.
    #[error(
        "line {0} of the departures list is not a Member id and the time they left, with or \
         without `comments`"
    )]
    UnreadableLine(usize),
    /// The database refused. The leaves before the one that failed are applied; running the
    /// command again applies the rest.
    #[error(transparent)]
    Failed(#[from] OperatorCommandError),
}

/// Applies again every leave in `departures`, the list [`list_departures`] wrote before a
/// database backup was restored, so that the restore brings no erased **Member** back
/// (ADR 0017).
///
/// Each **Member** listed whom the backup holds is erased as leaving erased them, their
/// **Comments** **Removed** again when the line says so, a
/// **Blocked** **Login** of theirs joining the block list again, and each
/// departure the backup does not hold is recorded again with the time the Member left. A
/// leave the restored database already holds is left alone, so running it twice changes
/// nothing more. The whole list is read before anything changes; blank lines are skipped.
///
/// # Errors
///
/// [`ReapplyLeavesError`]: a line that cannot be read, or the database's refusal.
pub async fn reapply_leaves(
    pool: &PgPool,
    block_list_key: &BlockListKey,
    departures: &str,
) -> Result<LeavesReapplied, ReapplyLeavesError> {
    let departures = read_departures(departures)?;
    let members = PgMemberRepository::new(pool, block_list_key);
    let mut erased_again = 0;
    for departure in &departures {
        let erased = reapply_leave(
            &members,
            departure.member_id,
            departure.comments,
            departure.departed_at,
        )
        .await
        .map_err(|_| OperatorCommandError)?;
        erased_again += usize::from(erased);
    }
    Ok(LeavesReapplied {
        listed: departures.len(),
        erased_again,
    })
}

/// Every departure of the list, in its order.
fn read_departures(list: &str) -> Result<Vec<ListedDeparture>, ReapplyLeavesError> {
    let lines = list.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            read_departure(line).ok_or(ReapplyLeavesError::UnreadableLine(index + 1))
        })
        .collect()
}

/// The departure a line of the list holds, or `None` when it is not one. A line of two words, as
/// every one written before the choice was recorded, is a leave that let the **Comments** stay.
fn read_departure(line: &str) -> Option<ListedDeparture> {
    let words: Vec<&str> = line.trim().split(' ').collect();
    let (member_id, departed_at, comments) = match words.as_slice() {
        [member_id, departed_at] => (member_id, departed_at, CommentsOnLeaving::Stay),
        [member_id, departed_at, COMMENTS_REMOVED] => {
            (member_id, departed_at, CommentsOnLeaving::Remove)
        }
        _ => return None,
    };
    Some(ListedDeparture {
        member_id: MemberId::new(Uuid::try_parse(member_id).ok()?),
        departed_at: OffsetDateTime::parse(departed_at, &Rfc3339).ok()?,
        comments,
    })
}
