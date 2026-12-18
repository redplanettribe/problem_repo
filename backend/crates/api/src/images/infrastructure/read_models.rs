//! The structs the read queries of the Images feature fill.

/// An **Image** of a post as the post's read shows it.
#[derive(Debug)]
pub struct ImageReadModel {
    /// The key its objects are kept under, which its address carries.
    pub key: String,
    /// What its poster said it shows; `None` when they said nothing.
    pub description: Option<String>,
    /// The width of the version the page shows, in pixels.
    pub width: i64,
    /// Its height, in pixels.
    pub height: i64,
}
