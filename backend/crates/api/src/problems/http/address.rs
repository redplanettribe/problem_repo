//! A **Problem's** address on the site (ADR 0018), and how a request writes the number of a post
//! of either kind.

use domain::problems::{PostKind, PostNumber};
use domain::text::slug;

use crate::solutions::{solution_number_path, solution_path};

/// The number of a post, a **Problem** or a **Solution**, as the site writes it (ADR 0018): digits
/// only, no sign, no leading zero, and small enough for the column. Anything else names no post,
/// so it is a 404 like a number never assigned, never a 400, and one post never answers at two
/// spellings of its number. A **Comment's** number is written the same way (ADR 0029).
pub fn post_number(text: &str) -> Option<i64> {
    let written_as_the_site_writes_it = text.bytes().all(|byte| byte.is_ascii_digit())
        && !text.starts_with('0')
        && !text.is_empty();
    written_as_the_site_writes_it
        .then(|| text.parse().ok())
        .flatten()
}

/// The path of the page of the **Problem** numbered `number` and titled `title`:
/// `/problemas/<number>-<slug>`, or `/problemas/<number>` when the title leaves no slug. The
/// frontend's `problemPath()` builds the same.
pub fn problem_path(number: i64, title: &str) -> String {
    let slug = slug(title);
    if slug.is_empty() {
        format!("/problemas/{number}")
    } else {
        format!("/problemas/{number}-{slug}")
    }
}

/// The path of the page of `post`, of either kind, whose title, or name when it is a **Solution**,
/// is `title`.
pub fn post_path(post: PostNumber, title: &str) -> String {
    match post.kind {
        PostKind::Problem => problem_path(post.number, title),
        PostKind::Solution => solution_path(post.number, title),
    }
}

/// The path of the page of the **Problem** numbered `number`, whatever its slug: the page
/// redirects it to its current address, or renders the `404` page when no visible **Problem**
/// has the number.
pub fn problem_number_path(number: i64) -> String {
    format!("/problemas/{number}")
}

/// The path of the page of `post`, of either kind, whatever its slug, as [`problem_number_path`].
pub fn post_number_path(post: PostNumber) -> String {
    match post.kind {
        PostKind::Problem => problem_number_path(post.number),
        PostKind::Solution => solution_number_path(post.number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problems_path_carries_its_number_and_the_slug_of_its_title() {
        assert_eq!(
            problem_path(12, "Falta alumbrado en el parque"),
            "/problemas/12-falta-alumbrado-en-el-parque"
        );
    }

    #[test]
    fn a_title_that_leaves_no_slug_gives_the_bare_number() {
        assert_eq!(problem_path(7, "¿?"), "/problemas/7");
    }
}
