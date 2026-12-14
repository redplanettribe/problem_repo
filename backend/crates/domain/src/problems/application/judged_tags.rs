use super::ports::ProblemRepository;
use crate::members::application::RepositoryError;
use crate::problems::{TagError, Tags};

/// The **Tags** a post or an edit puts on a **Problem**, from `field` as typed: each piece
/// judged for shape, then against what maintainers decided, as
/// [`TagRulings::judge`](crate::problems::TagRulings::judge) judges them, so a refused Tag
/// refuses the form and a merged one is followed to its target before the six are counted.
///
/// The rulings are read before the step that stores the form, so a refusal or a merge a
/// maintainer makes in that instant may miss it; the next form honours it.
///
/// # Errors
///
/// [`RepositoryError`] when the rulings could not be read. The rule the Tags break is the
/// inner error.
pub(super) async fn judged_tags<P: ProblemRepository>(
    problems: &P,
    field: &str,
) -> Result<Result<Tags, TagError>, RepositoryError> {
    let typed = match Tags::typed(field) {
        Ok(typed) => typed,
        Err(error) => return Ok(Err(error)),
    };
    if typed.is_empty() {
        return Ok(Ok(Tags::default()));
    }
    let rulings = problems.tag_rulings(&typed).await?;
    Ok(rulings.judge(typed))
}
