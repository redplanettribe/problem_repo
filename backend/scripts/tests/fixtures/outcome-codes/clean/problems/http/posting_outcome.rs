//! A refusal goes to `/publicar?error=titulo`.

/// Leads to `/publicar?error=titulo`.
pub fn refused() -> Response {
    // Never `error=titulo` by hand.
    see_other_with_code("/publicar", PostingPageError::Title) // as `?error=titulo`
}

/* A block comment, `?error=titulo`,
   and its second line, `?aviso=publicado`. */
pub const ACCEPT: &str = "image/*"; /* `?aviso=publicado` */

#[cfg(test)]
use std::fmt::Write;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_named() {
        assert_eq!(location(&refused()), "/publicar?error=titulo");
    }
}
