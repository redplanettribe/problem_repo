//! A **Comment's** addresses on the site (ADR 0029). Each hangs from the page of the **Post** the
//! **Comment** is under, whose path the caller has; `lib/api/comments.ts` in the frontend builds
//! those the site links to.

use domain::comments::ThreadOrder;

/// The path to keep of the **Comment** numbered `number`, under the **Post** whose page is at
/// `post_page`: it redirects to where the **Comment** is read, whichever page of the thread that is.
pub fn comment_path(post_page: &str, number: i64) -> String {
    format!("{post_page}/comentarios/{number}")
}

/// The path of the edit page of the **Comment** numbered `number`, under the **Post** whose page is at
/// `post_page`.
pub fn comment_edit_path(post_page: &str, number: i64) -> String {
    format!("{}/editar", comment_path(post_page, number))
}

/// The path of the page `page` of the thread of the **Post** whose page is at `post_page`, in its default
/// order: the bare path for the first. [`comment_fragment`] follows it, after whatever else goes in the
/// query string.
pub fn thread_page_path(post_page: &str, page: i64) -> String {
    ordered_thread_page_path(post_page, ThreadOrder::default(), page)
}

/// [`thread_page_path`] in `order`, which the path names when it is not the default one.
pub fn ordered_thread_page_path(post_page: &str, order: ThreadOrder, page: i64) -> String {
    let named = (order != ThreadOrder::default()).then(|| format!("orden={}", order.name()));
    let later = (page != 1).then(|| format!("pagina={page}"));
    let query: Vec<_> = named.into_iter().chain(later).collect();
    if query.is_empty() {
        post_page.to_owned()
    } else {
        format!("{post_page}?{}", query.join("&"))
    }
}

/// The path of the page `page` of a **Member's** own list of the **Comments** they wrote, which pages as
/// a thread does.
pub fn own_comments_path(page: i64) -> String {
    thread_page_path("/perfil/comentarios", page)
}

/// The fragment of the thread on the page of its **Post**, whose head says what was done to a
/// **Comment** that is no longer there.
pub const THREAD: &str = "#comentarios";

/// The fragment of the **Comment** numbered `number` on the page of the thread that holds it.
pub fn comment_fragment(number: i64) -> String {
    format!("#comentario-{number}")
}

/// The fragment of the form that writes a **Comment**, at the end of every page of a thread.
pub const COMMENT_FORM: &str = "#comentar";

/// The fragment of the form that answers the **Comment** numbered `number`, right under it.
pub fn reply_form_fragment(number: i64) -> String {
    format!("#responder-{number}")
}

/// The path of the form that writes a **Comment**, at the end of the thread on the page at
/// `post_page`. A browser carries its fragment along the redirect to the current address.
pub fn comment_form_path(post_page: &str) -> String {
    format!("{post_page}{COMMENT_FORM}")
}

/// Where a form about the **Comment** numbered `number` leads when nobody may see one with that
/// number: the site has no page there, so it is the `404` one. It names no **Post**, since that
/// would tell a **Hidden** **Comment** from a number never given.
pub fn comment_number_path(number: i64) -> String {
    format!("/comentarios/{number}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const POST: &str = "/problemas/12-falta-alumbrado";

    #[test]
    fn a_comments_path_hangs_from_the_page_of_its_post() {
        assert_eq!(
            comment_path(POST, 57),
            "/problemas/12-falta-alumbrado/comentarios/57"
        );
    }

    #[test]
    fn the_first_page_of_a_thread_is_the_page_of_its_post_and_a_later_one_names_itself() {
        assert_eq!(thread_page_path(POST, 1), POST);
        assert_eq!(
            thread_page_path(POST, 3),
            "/problemas/12-falta-alumbrado?pagina=3"
        );
    }

    #[test]
    fn the_order_that_is_not_the_default_is_named_before_the_page() {
        let newest = ThreadOrder::Newest;
        assert_eq!(
            ordered_thread_page_path(POST, newest, 1),
            "/problemas/12-falta-alumbrado?orden=recientes"
        );
        assert_eq!(
            ordered_thread_page_path(POST, newest, 3),
            "/problemas/12-falta-alumbrado?orden=recientes&pagina=3"
        );
    }
}
