use domain::comments::ThreadOrder;
use domain::problems::{PostKind, PostNumber};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::responses::ThreadOrderResponse;
use crate::problems::post_number;

/// Which page is asked for, of a thread or of a **Member's** own **Comments**. How many it holds is not the request's to say.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CommentPageParams {
    /// The 1-based page number; defaults to 1.
    #[param(minimum = 1)]
    pub page: Option<u32>,
}

/// The order a thread is read in, beside its page.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ThreadOrderParams {
    /// The order of the thread; `votos` when left out, and for any value that names no order.
    #[param(inline, value_type = Option<ThreadOrderResponse>)]
    #[serde(default, rename = "orden")]
    order: String,
}

impl From<ThreadOrderParams> for ThreadOrder {
    fn from(params: ThreadOrderParams) -> Self {
        Self::named(&params.order)
    }
}

/// What the form at the end of a thread posts, to write a **Comment** directly under its **Post**.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentForm {
    /// The **Comment**: 1 to 2,000 characters once cleaned.
    #[serde(default)]
    pub text: String,
    /// The page of the thread the form is on, which a refusal leads back to. Anything but a number
    /// from 1 is the first, and one past the last is the last.
    #[serde(default)]
    pub page: String,
    /// The order the thread was being read in, which `page` is one of and the browser is sent back
    /// in: `recientes`, or `votos`, the default for any other value.
    #[serde(default, rename = "orden")]
    pub order: String,
}

impl CommentForm {
    /// The page the form says it is on.
    pub fn page(&self) -> i64 {
        page_named(&self.page)
    }

    /// The order the form names.
    pub fn order(&self) -> ThreadOrder {
        ThreadOrder::named(&self.order)
    }
}

/// What the form under a **Comment** or a **Reply** posts, to write a **Reply**.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReplyForm {
    /// The **Reply**, by the rules of a **Comment**.
    #[serde(default)]
    pub text: String,
    /// The **Post** whose thread the form is in, `problem-<number>` or `solution-<number>`, for a
    /// refusal to lead back to that thread once the **Comment** answered is gone. The **Reply** is
    /// written on the **Post** of that **Comment** whatever this says.
    #[serde(default)]
    pub post: String,
    /// The page of that thread the form is on, for the same case, read as that of `CommentForm`.
    #[serde(default)]
    pub page: String,
    /// The order that thread was being read in, which the browser is sent back in, read as that of
    /// `CommentForm`.
    #[serde(default, rename = "orden")]
    pub order: String,
}

impl ReplyForm {
    /// The **Post** the form names, or `None` when what it names could not be one.
    pub fn post(&self) -> Option<PostNumber> {
        post_named(&self.post)
    }

    /// The page the form says it is on.
    pub fn page(&self) -> i64 {
        page_named(&self.page)
    }

    /// The order the form names.
    pub fn order(&self) -> ThreadOrder {
        ThreadOrder::named(&self.order)
    }
}

/// What the edit form of a **Comment** posts, a **Reply** or not.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentEditForm {
    /// The text that replaces the one stored, by the rules of `CommentForm`.
    #[serde(default)]
    pub text: String,
}

/// What a confirmation page of removing a **Comment**, a **Reply** or not, posts: where "Eliminar" was
/// pressed, in a thread or on the **Member's** own list, since a **Comment** already removed no longer
/// tells its thread.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentRemovalForm {
    /// The **Post** of that thread, `problem-<number>` or `solution-<number>`, or nothing for the list.
    /// It only says where to go next: the number in the path is what is removed.
    #[serde(default)]
    pub post: String,
    /// The page of that thread or of the list, read as that of `CommentForm`.
    #[serde(default)]
    pub page: String,
}

impl CommentRemovalForm {
    /// The **Post** the form names, or `None` when what it names could not be one.
    pub fn post(&self) -> Option<PostNumber> {
        post_named(&self.post)
    }

    /// The page the form names.
    pub fn page(&self) -> i64 {
        page_named(&self.page)
    }
}

/// What the pill of a **Comment** posts, a **Reply** or not, to cast a **Vote** or to withdraw one.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentVoteForm {
    /// The order the thread was being read in, which the browser is sent back in: `recientes`, or
    /// `votos`, the default for any other value.
    #[serde(default, rename = "orden")]
    pub order: String,
}

impl CommentVoteForm {
    /// The order the form names.
    pub fn order(&self) -> ThreadOrder {
        ThreadOrder::named(&self.order)
    }
}

/// The **Post** that `field` names, `problem-<number>` or `solution-<number>`.
fn post_named(field: &str) -> Option<PostNumber> {
    let (kind, number) = field.split_once('-')?;
    let kind = [PostKind::Problem, PostKind::Solution]
        .into_iter()
        .find(|known| known.name() == kind)?;
    let number = post_number(number)?;
    Some(PostNumber { kind, number })
}

/// The page of a thread that `field` names, or the first when it names none.
fn page_named(field: &str) -> i64 {
    post_number(field).unwrap_or(1)
}
