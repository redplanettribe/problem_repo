//! The HTTP API: feature modules, the router, the shared HTTP pieces and the process wiring.
//!
//! Feature modules (`comments`, `health`, `images`, `members`, `problems`, `reports`,
//! `solutions`) hold only their feature. Shared HTTP plumbing lives in `http`, process wiring in
//! `platform`, and `app` is the single composition root: it defines `AppState` and builds the
//! router. `cleanup` runs each feature's hourly cleanup, `operator_arguments` reads what several
//! features' Operator commands are given alike, and `sigv4` signs what several features' adapters
//! ask of AWS's APIs.

mod app;
mod cleanup;
mod comments;
mod health;
mod http;
mod images;
mod members;
mod operator_arguments;
mod platform;
mod problems;
mod randomness;
mod reports;
mod sigv4;
mod solutions;

pub use app::{AppState, openapi, openapi_json, router};
pub use cleanup::{CleanUpError, clean_up};
// The repositories are for the tests that arrange a Comment or a Vote on one, or ask their use cases
// without a page.
pub use comments::{
    CommentCommandError, CommentRemovals, CommentToHide, CommentToRemove, CommentToUnhide,
    PgCommentRepository, PgCommentVoteRepository, ReapplyCommentRemovalsError,
    UnreadableCommentCommand, UnreadableCommentRemovals, comment_removals_since,
    hide_comment_by_number, list_comment_removals, reapply_comment_removals,
    remove_comment_by_number, unhide_comment_by_number,
};
// What `member leave` is told of the Comments, for `server`, which does not depend on `domain`.
pub use domain::members::CommentsOnLeaving;
// Which kind of Post a command is about, for `server`, which does not depend on `domain`.
pub use domain::problems::PostKind;
pub use http::csrf::{InvalidPublicOrigin, PublicOrigin};
// The memory store is for the tests' app, the directory store for the tests that hold it to
// what the memory store promises, and the cleaner for the tests that hand it real files until
// the app holds it. `image remove` and `image reconcile` are for `server`, and the sample
// pictures for its `seed-pictures`. The repository is for the tests that arrange an Image as adding
// one stores it.
pub use images::{
    DirectoryStore, ImageCommandError, ImageToRemove, InvalidBucketSettings, JpegCleaner,
    MemoryStore, PgImageRepository, ReconcileCommandError, SeedPicturesError, SeededPictures,
    StoreAdapter, UnreadableImageCommand, reconcile_images, remove_image_by_key, seed_pictures,
};
// The cleanup, the Operator's commands and the sender are for `server`; the rest is what a test
// needs to log a Member in, stand up a Pending login, record a consent or a departure, or set an
// Avatar without walking through the site, and to read the Login code and the email to the
// Operator its app sent.
pub use members::{
    BlockListKey, CONSENT_VERSION, EmailToOperator, InvalidSesSettings, LOGIN_COOKIE,
    LeavesReapplied, LoginToUnblock, LoginToken, MemberCommandError, MemberToBlock, NoRandomness,
    OperatorCommandError, PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository,
    ReapplyLeavesError, RecordingSender, SESSION_COOKIE, SenderAdapter, SessionToken,
    UnreadableMemberCommand, block_by_username, insert_member, leave_by_username, list_departures,
    login_cookie, reapply_leaves, remove_avatar_by_username, remove_votes_by_username,
    send_operator_email_test, session_cookie, unblock_by_username, unblock_login_by_email,
};
pub use operator_arguments::NotADate;
pub use platform::config::{
    BucketConfig, Config, ConfigError, ImageStoreConfig, LoginCodeSenderConfig, OperatorAddresses,
    RepositoryHostsConfig, SesConfig,
};
pub use platform::db::{MIGRATOR, SchemaError, check_schema};
pub use platform::telemetry::{
    InvalidLogFormat, LogFormat, REQUEST_ID_HEADER, init_logging, subscriber,
};
// The threshold of similar Problems is for the test that holds it within the spec's bounds, and
// the repositories and `store_removal` for the tests that arrange a Problem, a Vote and the record
// of a Removed Post as posting, voting and removing store them.
pub use problems::{
    ListRemovalsError, PgProblemRepository, PgVoteRepository, PostCommandError, PostToHide,
    ProblemCommandError, ProblemToRemove, ReapplyRemovalsError, RemovalsReapplied,
    SIMILAR_PROBLEMS_THRESHOLD, UnreadablePostCommand, UnreadableProblemCommand,
    hide_post_by_number, list_removals, post_number_given, problem_removals_since,
    reapply_removals, remove_problem_by_number, store_removal, unhide_post_by_number,
};
pub use problems::{
    NotATag, TagCommandError, TagToMerge, allow_tag_by_name, merge_tag_by_name, refuse_tag_by_name,
    tag_given,
};
// The repository is for the tests that arrange a Report as sending one stores it.
pub use reports::{ListReportsError, PgReportRepository, list_reports, report_list_since};
// The repositories are for the tests that arrange a Solution, what it addresses and a check of a
// Repository as posting, saying and checking store them.
pub use solutions::{
    AddressingToStop, HostsAdapter, PgRepositoryCheckRepository, PgSolutionRepository,
    ReapplySolutionRemovalsError, SolutionCommandError, SolutionToRemove,
    UnreadableSolutionCommand, list_solution_removals, reapply_solution_removals,
    remove_solution_by_number, solution_removals_since, stop_addressing,
};
