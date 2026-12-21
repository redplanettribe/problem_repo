//! The commands a maintainer runs on a **Tag** (spec #311, "Refusing, allowing and merging"):
//! `backend tag refuse`, `backend tag allow` and `backend tag merge`. Each log line names the
//! Tag, unlike every other line about Tags: a maintainer typed it, and the log is how they read
//! what the command did.

use domain::problems::Tag;
use domain::problems::application::{MergeTagError, TaggedPosts, allow_tag, merge_tag, refuse_tag};
use sqlx::PgPool;

use super::infrastructure::PgTagRepository;

/// What `backend tag refuse`, `backend tag allow` or `backend tag merge` was given cannot be a
/// **Tag**. The command reads it before it connects to anything, so nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "`{0}` cannot be a Tag; write 2 to 30 letters, digits, single spaces or hyphens, beginning \
     and ending with a letter or a digit"
)]
pub struct NotATag(String);

/// The **Tag** a command was given, cleaned as a form cleans it, in any spelling.
///
/// # Errors
///
/// [`NotATag`] when it does not have a Tag's shape.
pub fn tag_given(typed: &str) -> Result<Tag, NotATag> {
    Tag::new(typed).map_err(|_| NotATag(typed.to_owned()))
}

/// What `backend tag merge --from <tag> --into <tag>` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagToMerge {
    from: Tag,
    into: Tag,
}

impl TagToMerge {
    /// Reads what the command was given: the **Tag** to merge away, and the one to merge it
    /// into, in the display form it takes.
    ///
    /// # Errors
    ///
    /// [`NotATag`] names the first of the two that does not have a Tag's shape.
    pub fn read(from: &str, into: &str) -> Result<Self, NotATag> {
        Ok(Self {
            from: tag_given(from)?,
            into: tag_given(into)?,
        })
    }
}

/// Why `backend tag refuse`, `backend tag allow` or `backend tag merge` changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TagCommandError {
    /// `backend tag allow` was given a **Tag** that is not refused.
    #[error("the Tag {0:?} is not refused; nothing changed")]
    NotRefused(String),
    /// `backend tag merge` was given a refused **Tag** to merge into.
    #[error("the Tag {0:?} is refused, so nothing is merged into it; nothing changed")]
    TargetRefused(String),
    /// The database refused; why is already in the log, and the **Tags** are as they were.
    #[error("the database refused; the Tags are as they were")]
    Failed,
}

/// Refuses `tag` now (spec #311): it comes off every **Problem** and every **Solution**,
/// **Hidden** ones included (spec #402), its row is deleted, and from then on a form that holds
/// it is refused. It logs the Tag and how many Problems and how many Solutions carried it, and
/// answers those counts.
///
/// # Errors
///
/// [`TagCommandError::Failed`] when the database refused.
pub async fn refuse_tag_by_name(pool: &PgPool, tag: &Tag) -> Result<TaggedPosts, TagCommandError> {
    let touched = refuse_tag(&PgTagRepository::new(pool), tag)
        .await
        .map_err(|_| TagCommandError::Failed)?;
    tracing::info!(
        tag = tag.display(),
        problems = touched.problems,
        solutions = touched.solutions,
        "a maintainer refused a Tag"
    );
    Ok(touched)
}

/// Forgets the refusal of `tag` (spec #311), so it may be typed again; it is put back on no
/// post. It logs the Tag.
///
/// # Errors
///
/// [`TagCommandError`] when the Tag was not refused, or the database refused.
pub async fn allow_tag_by_name(pool: &PgPool, tag: &Tag) -> Result<(), TagCommandError> {
    let allowed = allow_tag(&PgTagRepository::new(pool), tag)
        .await
        .map_err(|_| TagCommandError::Failed)?;
    if !allowed {
        return Err(TagCommandError::NotRefused(tag.display().to_owned()));
    }
    tracing::info!(tag = tag.display(), "a maintainer allowed a Tag");
    Ok(())
}

/// Merges one **Tag** into another now (spec #311): every **Problem** and every **Solution** that
/// carries the first carries the second in its place, once (spec #402), and a **Member** who
/// types the first later gets the second. It logs both Tags and how many Problems and how many
/// Solutions carried the first, and answers those counts.
///
/// # Errors
///
/// [`TagCommandError`] when the Tag to merge into is refused, or the database refused.
pub async fn merge_tag_by_name(
    pool: &PgPool,
    merge: &TagToMerge,
) -> Result<TaggedPosts, TagCommandError> {
    let (from, into) = (&merge.from, &merge.into);
    let touched = merge_tag(&PgTagRepository::new(pool), from, into)
        .await
        .map_err(|error| match error {
            MergeTagError::TargetRefused => {
                TagCommandError::TargetRefused(into.display().to_owned())
            }
            MergeTagError::Repository(_) => TagCommandError::Failed,
        })?;
    tracing::info!(
        from = from.display(),
        into = into.display(),
        problems = touched.problems,
        solutions = touched.solutions,
        "a maintainer merged a Tag"
    );
    Ok(touched)
}
