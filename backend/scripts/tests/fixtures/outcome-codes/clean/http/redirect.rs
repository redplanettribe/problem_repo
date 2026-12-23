pub fn refused(page: &str, code: &str) -> String {
    format!("{page}?error={code}")
}
