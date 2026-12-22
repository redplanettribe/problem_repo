//! What the list of either kind of post was asked to be narrowed by, looked up before it is read.

use domain::problems::{PostKind, Tag};
use sqlx::PgPool;

use crate::http::error::AppError;
use crate::problems::infrastructure::{self, CategoryReadModel, ListNarrowing};
use crate::solutions;

/// What a list was asked to be narrowed by, found: the **Category** as stored, and the **Tag**
/// with the display form a visible post of the list's kind carries it under.
pub struct Narrowed {
    pub category: Option<CategoryReadModel>,
    tag: Option<(Tag, String)>,
}

impl Narrowed {
    /// Looks up the Category whose slug is `category` and the Tag typed as `tag`, for the list of
    /// the posts of `kind`, answering `404` for one a person cannot see. A Tag only posts of the
    /// other kind carry is one, though the Tags are one pool (ADR 0027).
    pub async fn look_up(
        pool: &PgPool,
        kind: PostKind,
        category: Option<String>,
        tag: Option<String>,
    ) -> Result<Self, AppError> {
        let category = match category {
            Some(slug) => Some(
                infrastructure::category_by_slug(pool, &slug)
                    .await?
                    .ok_or(AppError::NoCategory)?,
            ),
            None => None,
        };
        let tag = match tag {
            Some(typed) => {
                // Folded by the `domain` crate, through a Tag's own cleaning: a text that could
                // not be a Tag is carried by no post.
                let tag = Tag::new(&typed).map_err(|_| AppError::NoTag(kind))?;
                let display = match kind {
                    PostKind::Problem => infrastructure::visible_tag(pool, &tag).await?,
                    PostKind::Solution => solutions::visible_tag(pool, &tag).await?,
                }
                .ok_or(AppError::NoTag(kind))?;
                Some((tag, display))
            }
            None => None,
        };
        Ok(Self { category, tag })
    }

    /// What the read queries narrow by.
    pub fn narrowing(&self) -> ListNarrowing<'_> {
        ListNarrowing {
            category: self
                .category
                .as_ref()
                .map(|category| category.slug.as_str()),
            tag: self.tag.as_ref().map(|(tag, _)| tag),
        }
    }

    /// The display form of the Tag, for the answer to name it by.
    pub fn tag_display(&self) -> Option<String> {
        self.tag.as_ref().map(|(_, display)| display.clone())
    }
}
