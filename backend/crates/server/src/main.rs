//! The `backend` binary. `backend migrate` applies the embedded migrations (ADR 0007);
//! `backend serve` checks every embedded migration is applied, then runs the HTTP API and,
//! every hour, the cleanup (ADR 0011).
//! `backend member leave --username <name> [--remove-comments]` is the Operator's command for a
//! **Member** who asks by email to leave the site, and
//! `backend member departures` and `backend member reapply-leaves` are the two the Operator
//! runs around the restore of a database backup (ADR 0017). `backend operator email-test`
//! proves that the site's email reaches the Operator's mailbox, and
//! `backend report list --since <date>` prints the **Reports** received since a date, and
//! `backend problem hide` and `backend problem unhide` take a **Problem** out of view and show
//! it again, and `backend member block` and `backend member unblock` stop a **Member** from
//! writing, hiding what they posted when asked, and let them write again, and
//! `backend login unblock` lifts the block of someone who left the site while **Blocked**
//! (spec #202), and `backend member remove-votes` removes every **Vote** of a **Blocked**
//! **Member**, on **Problems**, on **Solutions** and on **Comments** (specs #237, #402 and #516), and
//! `backend problem remove` erases any **Problem** (spec #249), and `backend problem removals`
//! and `backend problem reapply-removals` are the two the Operator runs around the restore of a
//! database backup so that it brings no erased Problem back, and
//! `backend image remove` and `backend member remove-avatar` erase one **Image** or one
//! **Avatar** for a maintainer answering a **Report** (spec #281), and `backend image reconcile`
//! is the last the Operator runs after the restore, so that no row points at a picture the
//! store no longer holds, and `backend tag refuse`, `backend tag allow` and `backend tag merge`
//! are a maintainer's only moderation of a **Tag** (spec #311), and `backend solution hide`,
//! `unhide`, `remove`, `removals` and `reapply-removals` do for a **Solution** what the `problem`
//! ones do, and `backend solution stop-addressing` deletes the statement that one addresses a
//! **Problem** (spec #333), and `backend comment hide`, `unhide` and `remove` hide a **Comment**,
//! show it again and erase it, with its **Replies** when asked, and `backend comment removals` and
//! `reapply-removals` do for the **Comments** what those of the `problem` ones do (spec #480).

use std::io::Write;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, anyhow};
use api::{
    AddressingToStop, AppState, BlockListKey, CommentRemovals, CommentToHide, CommentToRemove,
    CommentToUnhide, CommentsOnLeaving, Config, HostsAdapter, ImageToRemove, JpegCleaner,
    LogFormat, LoginCodeSenderConfig, LoginToUnblock, MIGRATOR, MemberToBlock, PostKind,
    PostToHide, ProblemToRemove, SenderAdapter, SolutionToRemove, StoreAdapter, TagToMerge,
    allow_tag_by_name, block_by_username, check_schema, clean_up, comment_removals_since,
    hide_comment_by_number, hide_post_by_number, init_logging, leave_by_username,
    list_comment_removals, list_departures, list_removals, list_reports, list_solution_removals,
    merge_tag_by_name, post_number_given, problem_removals_since, reapply_comment_removals,
    reapply_leaves, reapply_removals, reapply_solution_removals, reconcile_images,
    refuse_tag_by_name, remove_avatar_by_username, remove_comment_by_number, remove_image_by_key,
    remove_problem_by_number, remove_solution_by_number, remove_votes_by_username,
    report_list_since, router, send_operator_email_test, solution_removals_since, stop_addressing,
    tag_given, unblock_by_username, unblock_login_by_email, unhide_comment_by_number,
    unhide_post_by_number,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;

const USAGE: &str = "usage: backend <migrate|serve|member leave --username <name> [--remove-comments]\
    |member departures|member reapply-leaves\
    |member block --username <name> --reason <category> [--until <date>] [--hide-posts]\
    |member unblock --username <name>|member remove-votes --username <name>\
    |member remove-avatar --username <name>\
    |login unblock --email <address>\
    |operator email-test|report list --since <date>\
    |problem hide --number <n> --reason <category> [--note <text>]|problem unhide --number <n>\
    |problem remove --number <n> --reason <category>\
    |problem removals --since <date>|problem reapply-removals\
    |solution hide --number <n> --reason <category> [--note <text>]|solution unhide --number <n>\
    |solution remove --number <n> --reason <category>\
    |solution removals --since <date>|solution reapply-removals\
    |solution stop-addressing --number <n> --problem <n>\
    |comment hide --number <n> --reason <category> [--note <text>] [--with-replies]\
    |comment unhide --number <n> [--with-replies]\
    |comment remove --number <n> --reason <category> [--with-replies]\
    |comment removals --since <date>|comment reapply-removals\
    |image remove --key <key>|image reconcile\
    |tag refuse --tag <tag>|tag allow --tag <tag>|tag merge --from <tag> --into <tag>>";

/// The build's git SHA from the `GIT_SHA` build arg, or `dev` when it is unset.
const VERSION: &str = match option_env!("GIT_SHA") {
    Some(sha) if !sha.is_empty() => sha,
    _ => "dev",
};

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    // JSON lines unless LOG_FORMAT=pretty, filtered by RUST_LOG (observability decision #29).
    init_logging(LogFormat::from_env()?).context("cannot install the logger")?;

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["migrate", ..] => migrate().await,
        ["serve", ..] => serve().await,
        ["member", "leave", "--username", username, options @ ..] => {
            member_leave(username, options).await
        }
        ["member", "departures"] => member_departures().await,
        ["member", "reapply-leaves"] => member_reapply_leaves().await,
        [
            "member",
            "block",
            "--username",
            username,
            "--reason",
            reason,
            options @ ..,
        ] => member_block(username, reason, options).await,
        ["member", "unblock", "--username", username] => member_unblock(username).await,
        ["member", "remove-votes", "--username", username] => member_remove_votes(username).await,
        ["member", "remove-avatar", "--username", username] => member_remove_avatar(username).await,
        ["member", ..] => Err(anyhow!("unknown `member` command; {USAGE}")),
        ["login", "unblock", "--email", email] => login_unblock(email).await,
        ["login", ..] => Err(anyhow!("unknown `login` command; {USAGE}")),
        ["operator", "email-test"] => operator_email_test().await,
        ["operator", ..] => Err(anyhow!("unknown `operator` command; {USAGE}")),
        ["report", "list", "--since", since] => report_list(since).await,
        ["report", ..] => Err(anyhow!("unknown `report` command; {USAGE}")),
        ["problem", "hide", "--number", number, "--reason", reason] => {
            post_hide(PostKind::Problem, number, reason, None).await
        }
        [
            "problem",
            "hide",
            "--number",
            number,
            "--reason",
            reason,
            "--note",
            note,
        ] => post_hide(PostKind::Problem, number, reason, Some(note)).await,
        ["problem", "unhide", "--number", number] => post_unhide(PostKind::Problem, number).await,
        ["problem", "remove", "--number", number, "--reason", reason] => {
            problem_remove(number, reason).await
        }
        ["problem", "removals", "--since", since] => problem_removals(since).await,
        ["problem", "reapply-removals"] => problem_reapply_removals().await,
        ["problem", ..] => Err(anyhow!("unknown `problem` command; {USAGE}")),
        ["solution", "hide", "--number", number, "--reason", reason] => {
            post_hide(PostKind::Solution, number, reason, None).await
        }
        [
            "solution",
            "hide",
            "--number",
            number,
            "--reason",
            reason,
            "--note",
            note,
        ] => post_hide(PostKind::Solution, number, reason, Some(note)).await,
        ["solution", "unhide", "--number", number] => post_unhide(PostKind::Solution, number).await,
        ["solution", "remove", "--number", number, "--reason", reason] => {
            solution_remove(number, reason).await
        }
        ["solution", "removals", "--since", since] => solution_removals(since).await,
        ["solution", "reapply-removals"] => solution_reapply_removals().await,
        [
            "solution",
            "stop-addressing",
            "--number",
            number,
            "--problem",
            problem,
        ] => solution_stop_addressing(number, problem).await,
        ["solution", ..] => Err(anyhow!("unknown `solution` command; {USAGE}")),
        ["comment", arguments @ ..] => comment(arguments).await,
        ["image", "remove", "--key", key] => image_remove(key).await,
        ["image", "reconcile"] => image_reconcile().await,
        ["image", ..] => Err(anyhow!("unknown `image` command; {USAGE}")),
        ["tag", "refuse", "--tag", tag] => tag_refuse(tag).await,
        ["tag", "allow", "--tag", tag] => tag_allow(tag).await,
        ["tag", "merge", "--from", from, "--into", into] => tag_merge(from, into).await,
        ["tag", ..] => Err(anyhow!("unknown `tag` command; {USAGE}")),
        [other, ..] => Err(anyhow!("unknown command `{other}`; {USAGE}")),
        [] => Err(anyhow!("missing command; {USAGE}")),
    };
    // A failure is a log line like any other, so the platform's log viewer shows why the
    // process exited.
    Ok(match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = format!("{error:#}"), "backend failed");
            ExitCode::FAILURE
        }
    })
}

/// Applies every embedded migration not yet applied, each in its own transaction, then exits.
/// The same command runs on every backend restart in dev and as the production pre-deploy job.
async fn migrate() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("cannot connect to the database")?;
    MIGRATOR.run(&pool).await.context("migration failed")?;
    tracing::info!(
        embedded = MIGRATOR.iter().count(),
        "database schema is up to date"
    );
    pool.close().await;
    Ok(())
}

/// Makes the **Member** known by `username` leave the site, then exits: the same erasure as
/// the "Sí, dejar el sitio" button, for a Member who cannot log in and asked by email.
///
/// Their **Avatar** goes with them, its object deleted from the store `IMAGE_STORE` names. With
/// `--remove-comments` every **Comment** of theirs is **Removed** too, as with the box of the page;
/// without, they stay, posted by nobody. An option it does not know is refused before it connects:
/// once the Member is gone, the choice cannot be made again.
///
/// The log line carries the id the Member had, never the name, and whether their **Comments** were
/// removed: what the Operator's log of the request keeps (ADR 0017).
async fn member_leave(username: &str, options: &[&str]) -> anyhow::Result<()> {
    let comments = match options {
        [] => CommentsOnLeaving::Stay,
        ["--remove-comments"] => CommentsOnLeaving::Remove,
        _ => return Err(anyhow!("unknown `member leave` option; {USAGE}")),
    };
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, block_list_key) = operator_pool().await?;
    let left = leave_by_username(&pool, &store, &block_list_key, username, comments).await?;
    pool.close().await;
    let member_id = left.ok_or_else(|| anyhow!("no Member has that Username; nothing changed"))?;
    tracing::info!(
        %member_id,
        comments_removed = comments.are_removed(),
        "the Member left the site"
    );
    Ok(())
}

/// Writes the departures list to standard output, then exits: what the Operator saves before
/// restoring a database backup, for `backend member reapply-leaves` to read afterwards.
///
/// On success it logs nothing, so the output is the list and nothing else.
async fn member_departures() -> anyhow::Result<()> {
    let (pool, _) = operator_pool().await?;
    let departures = list_departures(&pool).await?;
    pool.close().await;
    std::io::stdout()
        .write_all(departures.as_bytes())
        .context("cannot write the departures list")
}

/// Applies again every leave of the departures list on standard input, then exits: what the
/// Operator runs after restoring a database backup, so that it brings no erased **Member**
/// back (ADR 0017).
///
/// The log line counts and names nobody: the ids are in the list the Operator holds.
async fn member_reapply_leaves() -> anyhow::Result<()> {
    let departures = std::io::read_to_string(std::io::stdin())
        .context("cannot read the departures list from standard input")?;
    let (pool, block_list_key) = operator_pool().await?;
    let reapplied = reapply_leaves(&pool, &block_list_key, &departures).await;
    pool.close().await;
    let reapplied = reapplied?;
    tracing::info!(
        listed = reapplied.listed,
        erased_again = reapplied.erased_again,
        "the leaves are applied again"
    );
    Ok(())
}

/// Blocks every **Login** of the **Member** known by `username`, then exits: what a
/// maintainer runs on someone who abuses the site. What it was given is read before it
/// connects, so an unknown reason or a date it cannot read changes nothing.
///
/// With `--hide-posts` it also hides every **Problem**, every **Solution** and every **Comment**
/// the Member posted, in the same transaction.
///
/// The log line, written by `api::block_by_username`, is its output: the Member's id, the reason,
/// when the block lapses and, with `--hide-posts`, how many **Problems**, **Solutions** and
/// **Comments** it hid, never the name.
async fn member_block(username: &str, reason: &str, options: &[&str]) -> anyhow::Result<()> {
    let read = |until| MemberToBlock::read(username, reason, until);
    let member = match options {
        [] => read(None)?,
        ["--until", until] => read(Some(until))?,
        ["--hide-posts"] => read(None)?.hiding_posts(),
        ["--until", until, "--hide-posts"] | ["--hide-posts", "--until", until] => {
            read(Some(until))?.hiding_posts()
        }
        _ => return Err(anyhow!("unknown `member block` option; {USAGE}")),
    };
    let (pool, block_list_key) = operator_pool().await?;
    let blocked = block_by_username(&pool, &block_list_key, &member).await;
    pool.close().await;
    blocked?;
    Ok(())
}

/// Lifts the block of the **Member** known by `username`, then exits: what a maintainer runs
/// when a block was a mistake.
async fn member_unblock(username: &str) -> anyhow::Result<()> {
    let (pool, block_list_key) = operator_pool().await?;
    let unblocked = unblock_by_username(&pool, &block_list_key, username).await;
    pool.close().await;
    let member_id = unblocked?;
    tracing::info!(%member_id, "the Member is no longer Blocked");
    Ok(())
}

/// Removes every **Vote** of the **Blocked** **Member** known by `username`, then exits: what
/// a maintainer runs when the Votes themselves were the abuse, after blocking them. The log
/// line, written by `api::remove_votes_by_username`, carries the id and how many Votes on
/// Problems, on Solutions and on Comments were removed, never the name.
async fn member_remove_votes(username: &str) -> anyhow::Result<()> {
    let (pool, block_list_key) = operator_pool().await?;
    let removed = remove_votes_by_username(&pool, &block_list_key, username).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Removes the **Avatar** of the **Member** known by `username`, then exits: what a maintainer
/// runs on a **Report** of a bad one sent by email (spec #281). Its object is deleted from the
/// store `IMAGE_STORE` names. The log line, written by `api::remove_avatar_by_username`, carries
/// the id, never the name nor the key.
async fn member_remove_avatar(username: &str) -> anyhow::Result<()> {
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, block_list_key) = operator_pool().await?;
    let removed = remove_avatar_by_username(&pool, &store, &block_list_key, username).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Takes the **Login** of someone who left the site while **Blocked** off the block list, by
/// its address, then exits: what a maintainer runs when such a block was a mistake. An address
/// it cannot read is refused before it connects.
///
/// The log line names nobody: the list holds no address, and the log keeps none either.
async fn login_unblock(email: &str) -> anyhow::Result<()> {
    let login = LoginToUnblock::read(email)?;
    let (pool, block_list_key) = operator_pool().await?;
    let unblocked = unblock_login_by_email(&pool, &block_list_key, &login).await;
    pool.close().await;
    unblocked?;
    tracing::info!("the Login is no longer on the block list");
    Ok(())
}

/// Sends the fixed test email to the Operator by the route the site's own emails to them take,
/// then exits; it fails when the sender refuses the email. It reads only how the site sends
/// email, so it needs no database.
async fn operator_email_test() -> anyhow::Result<()> {
    let sender = SenderAdapter::from_config(&LoginCodeSenderConfig::from_env()?)?;
    send_operator_email_test(&sender).await?;
    tracing::info!("the test email to the Operator was handed over for delivery");
    Ok(())
}

/// Writes every **Report** received since the start of the day `since`, in UTC, to standard
/// output, oldest first, then exits: what the Operator reads when the emails stopped at the
/// site-wide cap or failed (spec #202). A date it cannot read is refused before it connects.
///
/// On success it logs nothing, so the output is the list and nothing else.
async fn report_list(since: &str) -> anyhow::Result<()> {
    let since = report_list_since(since)?;
    let (pool, _) = operator_pool().await?;
    let reports = list_reports(&pool, since).await;
    pool.close().await;
    std::io::stdout()
        .write_all(reports?.as_bytes())
        .context("cannot write the list of Reports")
}

/// Takes a **Post** of `kind` out of view, then exits: what a maintainer runs on a **Report** that
/// holds. What it was given is read before it connects, so an unknown reason changes nothing.
///
/// The log line, written by `api::hide_post_by_number`, is its output: the number, the reason and
/// whether a note was given, never the note nor what the **Post** says.
async fn post_hide(
    kind: PostKind,
    number: &str,
    reason: &str,
    note: Option<&str>,
) -> anyhow::Result<()> {
    let post = PostToHide::read(kind, number, reason, note)?;
    let (pool, _) = operator_pool().await?;
    let hidden = hide_post_by_number(&pool, &post).await;
    pool.close().await;
    hidden?;
    Ok(())
}

/// Shows a **Hidden** **Post** of `kind` again, then exits: what a maintainer runs when a hide was
/// a mistake. The log line, written by `api::unhide_post_by_number`, carries the number and the
/// reason it had been hidden for.
async fn post_unhide(kind: PostKind, number: &str) -> anyhow::Result<()> {
    let post = post_number_given(kind, number)?;
    let (pool, _) = operator_pool().await?;
    let shown = unhide_post_by_number(&pool, post).await;
    pool.close().await;
    shown?;
    Ok(())
}

/// Erases a **Problem**, **Hidden** or not, posted by a **Member** or by nobody, then exits:
/// what a maintainer runs on a data request or plainly illegal content (spec #249). What it
/// was given is read before it connects, so an unknown reason changes nothing. It asks for no
/// confirmation, as no command does; a maintainer who is unsure hides first.
///
/// Its **Images** go with it, their objects deleted from the store `IMAGE_STORE` names.
///
/// The log line, written by `api::remove_problem_by_number`, is its output: the number, the
/// reason and how many **Votes**, **Reports** and **Images** went, never the text.
async fn problem_remove(number: &str, reason: &str) -> anyhow::Result<()> {
    let problem = ProblemToRemove::read(number, reason)?;
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, _) = operator_pool().await?;
    let removed = remove_problem_by_number(&pool, &store, &problem).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Erases a **Solution**, **Hidden** or not, posted by a **Member** or by nobody, then exits:
/// what a maintainer runs on a data request or plainly illegal content. What it was given is
/// read before it connects, and it asks for no confirmation, as `problem remove` does not.
///
/// Its **Images** go with it, their objects deleted from the store `IMAGE_STORE` names.
///
/// The log line, written by `api::remove_solution_by_number`, is its output: the number, the
/// reason and how many **Votes**, statements, **Reports** and **Images** went, never what the
/// **Solution** was.
async fn solution_remove(number: &str, reason: &str) -> anyhow::Result<()> {
    let solution = SolutionToRemove::read(number, reason)?;
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, _) = operator_pool().await?;
    let removed = remove_solution_by_number(&pool, &store, &solution).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Writes the list of removals of **Solutions** since the start of the day `since`, in UTC, to
/// standard output, then exits: what the Operator saves before restoring a database backup,
/// beside the list of **Problems**, for `backend solution reapply-removals` to read afterwards.
/// A date it cannot read is refused before it connects.
///
/// On success it logs nothing, so the output is the list and nothing else.
async fn solution_removals(since: &str) -> anyhow::Result<()> {
    let since = solution_removals_since(since)?;
    let (pool, _) = operator_pool().await?;
    let removals = list_solution_removals(&pool, since).await;
    pool.close().await;
    std::io::stdout()
        .write_all(removals?.as_bytes())
        .context("cannot write the list of removals")
}

/// Applies again every removal of the list of **Solutions** on standard input, then exits: what
/// the Operator runs after restoring a database backup, and after re-applying the leaves and the
/// removals of **Comments**. The lists of **Problems** and of **Comments** are refused, and their
/// commands refuse this one.
///
/// The log line, written by `api::reapply_solution_removals`, counts: how many removals were
/// listed and how many Solutions were erased again.
async fn solution_reapply_removals() -> anyhow::Result<()> {
    let removals = std::io::read_to_string(std::io::stdin())
        .context("cannot read the list of removals from standard input")?;
    let (pool, _) = operator_pool().await?;
    let reapplied = reapply_solution_removals(&pool, &removals).await;
    pool.close().await;
    reapplied?;
    Ok(())
}

/// Deletes the statement that a **Solution** addresses a **Problem**, whoever made it, then
/// exits: what a maintainer runs on a **Report** that it does not. Both numbers are read before
/// it connects. The log line, written by `api::stop_addressing`, carries the two numbers.
async fn solution_stop_addressing(number: &str, problem: &str) -> anyhow::Result<()> {
    let addressing = AddressingToStop::read(number, problem)?;
    let (pool, _) = operator_pool().await?;
    let stopped = stop_addressing(&pool, &addressing).await;
    pool.close().await;
    stopped?;
    Ok(())
}

/// Runs the `backend comment` command that `arguments` name.
async fn comment(arguments: &[&str]) -> anyhow::Result<()> {
    match arguments {
        ["hide", "--number", number, "--reason", reason, options @ ..] => {
            comment_hide(number, reason, options).await
        }
        ["unhide", "--number", number, options @ ..] => comment_unhide(number, options).await,
        [
            "remove",
            "--number",
            number,
            "--reason",
            reason,
            options @ ..,
        ] => comment_remove(number, reason, options).await,
        ["removals", "--since", since] => comment_removals(since).await,
        ["reapply-removals"] => comment_reapply_removals().await,
        _ => Err(anyhow!("unknown `comment` command; {USAGE}")),
    }
}

/// Takes a **Comment** or a **Reply** out of view, then exits: what a maintainer runs on a
/// **Report** that holds. What it was given is read before it connects, so an unknown reason changes
/// nothing.
///
/// With `--with-replies` it hides every **Reply** under it too, but those already **Hidden**, which
/// keep their own reason.
///
/// The log line, written by `api::hide_comment_by_number`, is its output: the number, the reason,
/// whether a note was given and how many **Replies** were hidden with it, never the note, a text nor
/// a name.
async fn comment_hide(number: &str, reason: &str, options: &[&str]) -> anyhow::Result<()> {
    let read = |note| CommentToHide::read(number, reason, note);
    let comment = match options {
        [] => read(None)?,
        ["--note", note] => read(Some(note))?,
        ["--with-replies"] => read(None)?.with_replies(),
        ["--note", note, "--with-replies"] | ["--with-replies", "--note", note] => {
            read(Some(note))?.with_replies()
        }
        _ => return Err(anyhow!("unknown `comment hide` option; {USAGE}")),
    };
    let (pool, _) = operator_pool().await?;
    let hidden = hide_comment_by_number(&pool, &comment).await;
    pool.close().await;
    hidden?;
    Ok(())
}

/// Shows a **Hidden** **Comment** or **Reply** again, then exits: what a maintainer runs when a hide
/// was a mistake. With `--with-replies` it shows the **Replies** **Hidden** together with it too, and
/// never one **Hidden** for its own reason.
///
/// The log line, written by `api::unhide_comment_by_number`, carries the number, the reason it had
/// been hidden for and how many **Replies** came back with it.
async fn comment_unhide(number: &str, options: &[&str]) -> anyhow::Result<()> {
    let comment = CommentToUnhide::read(number)?;
    let comment = match options {
        [] => comment,
        ["--with-replies"] => comment.with_replies(),
        _ => return Err(anyhow!("unknown `comment unhide` option; {USAGE}")),
    };
    let (pool, _) = operator_pool().await?;
    let shown = unhide_comment_by_number(&pool, &comment).await;
    pool.close().await;
    shown?;
    Ok(())
}

/// Erases a **Comment** or a **Reply**, **Hidden** or not, posted by a **Member** or by nobody, then
/// exits: what a maintainer runs on a data request or plainly illegal content (spec #480). What it
/// was given is read before it connects, and it asks for no confirmation, as `problem remove` does
/// not.
///
/// With `--with-replies` it erases every **Reply** under it too; without, they stay under a
/// placeholder.
///
/// The log line, written by `api::remove_comment_by_number`, is its output: the number, the reason,
/// how many **Replies** and **Reports** went and whether a placeholder stays, never a text nor a
/// name.
async fn comment_remove(number: &str, reason: &str, options: &[&str]) -> anyhow::Result<()> {
    let comment = CommentToRemove::read(number, reason)?;
    let comment = match options {
        [] => comment,
        ["--with-replies"] => comment.with_replies(),
        _ => return Err(anyhow!("unknown `comment remove` option; {USAGE}")),
    };
    let (pool, _) = operator_pool().await?;
    let removed = remove_comment_by_number(&pool, &comment).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Writes the list of removals of **Comments** since the start of the day `since`, in UTC, to
/// standard output, then exits: what the Operator saves before restoring a database backup,
/// beside the lists of **Problems** and of **Solutions**, for `backend comment reapply-removals` to
/// read afterwards. A date it cannot read is refused before it connects.
///
/// On success it logs nothing, so the output is the list and nothing else.
async fn comment_removals(since: &str) -> anyhow::Result<()> {
    let since = comment_removals_since(since)?;
    let (pool, _) = operator_pool().await?;
    let removals = list_comment_removals(&pool, since).await;
    pool.close().await;
    std::io::stdout()
        .write_all(removals?.as_bytes())
        .context("cannot write the list of removals")
}

/// Applies again every removal of the list of **Comments** on standard input, then exits: what the
/// Operator runs after restoring a database backup, after re-applying the leaves and before
/// re-applying the removals of **Problems** and of **Solutions**, whose lists it refuses, as their
/// commands refuse this one. The whole list is read before it connects, so a line it cannot read
/// changes nothing.
///
/// The log line, written by `api::reapply_comment_removals`, counts: how many removals were listed
/// and how many **Comments** were erased again.
async fn comment_reapply_removals() -> anyhow::Result<()> {
    let removals = std::io::read_to_string(std::io::stdin())
        .context("cannot read the list of removals from standard input")?;
    let removals = CommentRemovals::read(&removals)?;
    let (pool, _) = operator_pool().await?;
    let reapplied = reapply_comment_removals(&pool, &removals).await;
    pool.close().await;
    reapplied?;
    Ok(())
}

/// Erases one **Image**, row then objects, then exits: what a maintainer runs on a **Report**
/// about it that does not call for removing its **Problem** or its **Solution** (specs #281 and
/// #333). Whoever posted it, **Hidden** or posted by nobody, and its edit mark is
/// left as it was, since the poster did not edit. The key, which the **Image's** address shows,
/// is read before it connects, so a malformed one changes nothing; its objects are deleted from
/// the store `IMAGE_STORE` names.
///
/// The log line, written by `api::remove_image_by_key`, is its output: which kind of post
/// the **Image** was on, its number and the key, nothing the **Image** shows.
async fn image_remove(key: &str) -> anyhow::Result<()> {
    let image = ImageToRemove::read(key)?;
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, _) = operator_pool().await?;
    let removed = remove_image_by_key(&pool, &store, &image).await;
    pool.close().await;
    removed?;
    Ok(())
}

/// Drops every row whose picture the store `IMAGE_STORE` names does not hold, then exits: what
/// the Operator runs after restoring a database backup, last, once the leaves and the removals
/// are applied again (spec #281). A picture deleted after the dump comes back as a row with no
/// object; the row of an **Image** missing either object is deleted and an **Avatar** key whose
/// object is missing is cleared. A store that fails drops nothing and fails the command, as
/// "missing" is the store's answer, never its silence; so does a store that holds no object at
/// all while rows point at pictures, which is what a misnamed or unmounted one answers.
///
/// The log line, written by `api::reconcile_images`, is its output: how many **Image** rows it
/// dropped, in all and of each kind of post, and how many **Avatar** keys it cleared, nothing
/// of whose they were.
async fn image_reconcile() -> anyhow::Result<()> {
    let store = StoreAdapter::from_config(&Config::from_env()?.image_store)?;
    let (pool, _) = operator_pool().await?;
    let reconciled = reconcile_images(&pool, &store).await;
    pool.close().await;
    reconciled?;
    Ok(())
}

/// Writes the list of removals of **Problems** since the start of the day `since`, in UTC, to standard output,
/// then exits: what the Operator saves before restoring a database backup, for
/// `backend problem reapply-removals` to read afterwards. A date it cannot read is refused
/// before it connects.
///
/// On success it logs nothing, so the output is the list and nothing else.
async fn problem_removals(since: &str) -> anyhow::Result<()> {
    let since = problem_removals_since(since)?;
    let (pool, _) = operator_pool().await?;
    let removals = list_removals(&pool, since).await;
    pool.close().await;
    std::io::stdout()
        .write_all(removals?.as_bytes())
        .context("cannot write the list of removals")
}

/// Applies again every removal of the list of **Problems** on standard input, then exits: what the
/// Operator runs after restoring a database backup, and after re-applying the leaves and the
/// removals of **Comments**, so that it brings no erased **Problem** back and hands no **Removed**
/// Problem's number to a new one.
///
/// The log line counts: how many removals were listed and how many Problems were erased again.
async fn problem_reapply_removals() -> anyhow::Result<()> {
    let removals = std::io::read_to_string(std::io::stdin())
        .context("cannot read the list of removals from standard input")?;
    let (pool, _) = operator_pool().await?;
    let reapplied = reapply_removals(&pool, &removals).await;
    pool.close().await;
    let reapplied = reapplied?;
    tracing::info!(
        listed = reapplied.listed,
        removed_again = reapplied.removed_again,
        "the removals are applied again"
    );
    Ok(())
}

/// Refuses a **Tag**, then exits: it comes off every **Problem** and every **Solution**,
/// **Hidden** ones included, and from then on a form that holds it is refused. What it was given
/// is read before it connects, so a word that cannot be a Tag changes nothing.
///
/// The log line, written by `api::refuse_tag_by_name`, is its output: the Tag, which a
/// maintainer typed, and how many Problems and how many Solutions carried it.
async fn tag_refuse(tag: &str) -> anyhow::Result<()> {
    let tag = tag_given(tag)?;
    let (pool, _) = operator_pool().await?;
    let refused = refuse_tag_by_name(&pool, &tag).await;
    pool.close().await;
    refused?;
    Ok(())
}

/// Forgets the refusal of a **Tag**, then exits: it may be typed again, and is put back on no
/// post. The log line, written by `api::allow_tag_by_name`, names the Tag.
async fn tag_allow(tag: &str) -> anyhow::Result<()> {
    let tag = tag_given(tag)?;
    let (pool, _) = operator_pool().await?;
    let allowed = allow_tag_by_name(&pool, &tag).await;
    pool.close().await;
    allowed?;
    Ok(())
}

/// Merges one **Tag** into another, then exits: every **Problem** and every **Solution** that
/// carries the first carries the second in its place, and a **Member** who types the first later
/// gets the second. What it was given is read before it connects, so a word that cannot be a Tag
/// changes nothing.
///
/// The log line, written by `api::merge_tag_by_name`, is its output: both Tags and how many
/// Problems and how many Solutions carried the first.
async fn tag_merge(from: &str, into: &str) -> anyhow::Result<()> {
    let merge = TagToMerge::read(from, into)?;
    let (pool, _) = operator_pool().await?;
    let merged = merge_tag_by_name(&pool, &merge).await;
    pool.close().await;
    merged?;
    Ok(())
}

/// The one connection an Operator's command works over, and the key of the block list, which
/// a command that erases, blocks or unblocks a **Login** hashes with.
async fn operator_pool() -> anyhow::Result<(PgPool, BlockListKey)> {
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&config.database_url)
        .await
        .context("cannot connect to the database")?;
    // An erasure names every table that holds something of a Member, so no command of the
    // Operator runs against a schema other than the one this binary was built for.
    check_schema(&pool)
        .await
        .context("the database schema check failed")?;
    Ok((pool, config.block_list_key))
}

async fn serve() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    let email_sender = SenderAdapter::from_config(&config.login_code_sender)?;
    let image_store = StoreAdapter::from_config(&config.image_store)?;
    let repository_hosts = HostsAdapter::from_config(config.repository_hosts);
    // Said at every start, since the default is silent and `sample` accepts invented
    // Repositories.
    tracing::info!(
        repository_hosts = config.repository_hosts.name(),
        "what answers for the hosts of Repositories is selected"
    );

    // Connect lazily: after startup, a database blip fails readiness, not the process.
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&config.database_url)
        .context("invalid DATABASE_URL")?;

    // Never serve against a schema older than the binary (ADR 0007): exit before binding, so
    // the container never becomes ready and the previous release keeps serving.
    check_schema(&pool)
        .await
        .context("the database schema check failed")?;

    let listener = TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("cannot bind {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, version = VERSION, "listening");

    // Not awaited: it runs for as long as the API serves, and ends with the process.
    tokio::spawn(clean_up_every_hour(
        pool.clone(),
        image_store.clone(),
        config.block_list_key.clone(),
    ));

    axum::serve(
        listener,
        router(AppState {
            pool,
            version: VERSION,
            public_origin: config.public_origin,
            email_sender,
            block_list_key: config.block_list_key,
            image_store,
            image_cleaner: JpegCleaner::new(),
            repository_hosts,
        })
        // The TCP peer, which the client is resolved from (ADR 0015).
        .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")
}

/// How often the cleanup runs.
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Runs the cleanup at start and then every hour, for as long as the API serves.
///
/// A run that fails is logged and the next one tries again: nothing depends on it, because
/// lookups ignore what it would have deleted.
async fn clean_up_every_hour(
    pool: PgPool,
    image_store: StoreAdapter,
    block_list_key: BlockListKey,
) {
    let mut interval = tokio::time::interval(CLEANUP_INTERVAL);
    // After a stall, run once and wait the full hour, rather than catching up in a burst.
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        if let Err(error) = clean_up(&pool, &image_store, &block_list_key).await {
            tracing::warn!(%error, "the hourly cleanup failed; it runs again in an hour");
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "cannot listen for Ctrl-C");
        }
    };
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "cannot listen for SIGTERM"),
        }
    };
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
