use domain::comments::{AnsweredComment, CommentState, StoredComment, TextPiece, text_pieces};
use domain::problems::{PostKind, PostNumber};
use domain::text;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::comments::infrastructure::{
    CommentReadModel, SingleCommentReadModel, ThreadCommentReadModel, ThreadCountReadModel,
};
use crate::http::pagination::PageRequest;
use crate::http::posted_by::PostedByResponse;

/// One page of the thread of a **Post**: the **Comments** under it, oldest first.
// Named `ThreadPage` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ThreadPage)]
pub struct ThreadPageResponse {
    /// The **Comments** directly under the **Post** that this page holds, at most 20, oldest
    /// first; empty when the thread is, and past its last page.
    pub comments: Vec<ThreadCommentResponse>,
    /// The page asked for, which may be past the last.
    #[schema(minimum = 1)]
    pub page: u32,
    /// How many pages the thread has, and so which one is the last. A thread with no
    /// **Comments** has one, which is empty.
    #[schema(minimum = 1)]
    pub total_pages: i64,
    /// How many **Comments** the thread holds across every page, **Replies** included.
    #[schema(minimum = 0)]
    pub comment_count: i64,
}

impl ThreadPageResponse {
    /// The page `request` asked for of the thread of a **Post** that `post_posted_by` posted.
    pub fn new(
        request: PageRequest,
        comments: Vec<ThreadCommentReadModel>,
        count: &ThreadCountReadModel,
        post_posted_by: Option<&str>,
    ) -> Self {
        let per_page = request.limit();
        Self {
            comments: comments
                .into_iter()
                .map(|comment| ThreadCommentResponse::new(comment, post_posted_by))
                .collect(),
            page: request.page,
            total_pages: (count.directly_under_the_post.max(1) + per_page - 1) / per_page,
            comment_count: count.comment_count,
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
    /// once it has 100, those the thread leaves out counted too. It says nothing of the reader,
    /// nor of a **Hidden** **Post**, under which nobody writes.
    pub takes_replies: bool,
    /// Every one of its **Replies**, oldest first.
    pub replies: Vec<CommentResponse>,
}

impl ThreadCommentResponse {
    fn new(read: ThreadCommentReadModel, post_posted_by: Option<&str>) -> Self {
        let ThreadCommentReadModel { comment, replies } = read;
        Self {
            takes_replies: takes_replies(&comment),
            comment: CommentResponse::new(comment, post_posted_by),
            replies: replies
                .into_iter()
                .map(|reply| CommentResponse::new(reply, post_posted_by))
                .collect(),
        }
    }
}

/// Whether `comment`, which a thread shows directly under its **Post**, takes one more **Reply**:
/// the rule is the `domain` crate's, which judges one again when it is written.
fn takes_replies(comment: &CommentReadModel) -> bool {
    let answered = AnsweredComment {
        comment: StoredComment {
            number: comment.number,
            state: CommentState::Shown,
        },
        above: None,
    };
    answered
        .judge(usize::try_from(comment.stored_replies).unwrap_or(usize::MAX))
        .is_ok()
}

/// A **Comment**, a **Reply** or not, as anyone reads it.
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
    /// When it was written. RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
    /// When its **Member** last edited it, or null when they never did. RFC 3339.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub edited_at: Option<OffsetDateTime>,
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
            written_at: comment.written_at,
            edited_at: comment.edited_at,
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
    /// The page of that **Post's** thread that holds it for the reader asking; a **Reply's** is
    /// that of the **Comment** it hangs under. It can change, so it is worked out each time.
    #[schema(minimum = 1)]
    pub page: i64,
    /// Its text split into pieces, as `Comment` carries it.
    pub text: Vec<TextPieceResponse>,
}

impl SingleCommentResponse {
    /// `comment`, on the page `page` of the thread of `post`.
    pub fn new(comment: &SingleCommentReadModel, post: CommentedPostResponse, page: i64) -> Self {
        Self {
            post,
            page,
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
