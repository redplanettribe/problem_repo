pub fn refused() -> Response {
    see_other("/publicar?error=titulo".to_owned())
}
