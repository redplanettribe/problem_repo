use super::ports::{SolutionContent, SolutionRepository};
use crate::members::application::RepositoryError;
use crate::problems::application::{TagRepository, judged_tags};
use crate::problems::{CategoryChoice, CategoryError, TagError};
use crate::solutions::{SolutionError, SolutionText};

/// What a **Member** types and ticks in a form of a **Solution**, posting one or editing it.
#[derive(Debug, Clone, Copy)]
pub(super) struct TypedForm<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub where_to_use: Option<&'a str>,
    /// The slugs of the **Categories** ticked, in any order.
    pub categories: &'a [&'a str],
    /// The **Tags**, as typed in their one field, separated by commas.
    pub tags: &'a str,
}

/// A rule that what a form of a **Solution** holds breaks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SolutionFormError {
    /// A rule of the **Solution's** text.
    #[error(transparent)]
    Text(#[from] SolutionError),
    /// A rule of the choice of **Categories** (ADR 0026, ADR 0027).
    #[error(transparent)]
    Categories(#[from] CategoryError),
    /// A rule of the **Tags** (ADR 0026, ADR 0027).
    #[error(transparent)]
    Tags(#[from] TagError),
}

/// What `typed` makes of a **Solution**, or the first rule it breaks: of the text, then of the
/// **Categories**, then of the **Tags**, each judged as a **Problem's** are.
///
/// # Errors
///
/// [`RepositoryError`] when the list of **Categories** or what maintainers decided about the
/// **Tags** could not be read. The rule broken is the inner error.
pub(super) async fn judged_form<S: SolutionRepository, T: TagRepository>(
    solutions: &S,
    tag_pool: &T,
    typed: TypedForm<'_>,
) -> Result<Result<SolutionContent, SolutionFormError>, RepositoryError> {
    let known = solutions.category_slugs().await?;
    let tags = judged_tags(tag_pool, typed.tags).await?;
    let content = || {
        Ok(SolutionContent {
            text: SolutionText::new(typed.name, typed.description, typed.where_to_use)?,
            categories: CategoryChoice::new(typed.categories, &known)?,
            tags: tags?,
        })
    };
    Ok(content())
}
