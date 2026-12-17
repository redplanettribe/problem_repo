//! The request DTOs of the Images feature, private to `http`.

use utoipa::ToSchema;

/// The form that adds an **Image** to a post, of either kind: a multipart body whose parts come
/// in this order, so that a body Next.js cut short loses nothing but the end of the file.
// Named `ImageForm` in the API contract. Only the contract reads it: the route reads the parts
// one by one as they arrive, which no extractor of a whole form does.
#[derive(ToSchema)]
#[schema(as = ImageForm)]
#[expect(
    dead_code,
    reason = "it describes the multipart body in the contract; the route reads the parts itself"
)]
pub struct ImageForm {
    /// What the picture shows, for whoever cannot see it: read as one line, at most 200
    /// characters; empty or absent is none.
    #[schema(required = false, max_length = 200)]
    description: String,
    /// The picture: a JPEG, a PNG or a WebP, told from its bytes, of at most 8 MB and 50
    /// megapixels.
    #[schema(value_type = String, content_media_type = "application/octet-stream")]
    file: Vec<u8>,
}
