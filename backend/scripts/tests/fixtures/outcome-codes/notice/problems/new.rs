pub fn posted(page: &str) -> Response {
    see_other(format!("{page}?aviso=publicado"))
}
