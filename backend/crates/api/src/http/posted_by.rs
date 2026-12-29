//! **Posted by**, as the reads of every kind of post, and of a **Comment**, send it.

use domain::members::Username;
use serde::Serialize;
use utoipa::ToSchema;

/// The **Member** a **Problem**, a **Solution** or a **Comment** is **posted by**, as the site
/// names them and as the address of their **Public page** spells them, so no page folds a
/// **Username** itself (ADR 0013, ADR 0021).
// Named `PostedBy` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PostedBy)]
pub struct PostedByResponse {
    /// The **Username**, exactly as the Member typed it, which is how the site shows it.
    pub username: String,
    /// The **Username's** folded form: lowercased, accents removed, ñ read as n.
    pub username_folded: String,
}

impl From<String> for PostedByResponse {
    /// The folding is the `domain` crate's, applied again to the stored name.
    fn from(username: String) -> Self {
        let username = Username::from_storage(username);
        Self {
            username_folded: username.folded().to_owned(),
            username: username.as_typed().to_owned(),
        }
    }
}
