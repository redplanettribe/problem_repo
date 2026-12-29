use domain::problems::{PostKind, PostNumber};

use crate::problems::problem_path;
use crate::solutions::solution_path;

/// The path of the page of `post`, of either kind, whose title, or name when it is a **Solution**, is
/// `title`.
pub fn post_page_path(post: PostNumber, title: &str) -> String {
    match post.kind {
        PostKind::Problem => problem_path(post.number, title),
        PostKind::Solution => solution_path(post.number, title),
    }
}
