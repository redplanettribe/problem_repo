use serde::Deserialize;
use utoipa::ToSchema;

/// What the **Report** form at `/problemas/<number>-<slug>/reportar`,
/// `/soluciones/<number>-<slug>/reportar`, or either followed by `/comentarios/<number>/reportar`
/// for a **Comment**, posts.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportForm {
    /// The reason picked: `personal-data`, `spam`, `offensive-or-illegal` or `other`. A form
    /// without the field, or with any other value, is answered as one where no reason was
    /// picked.
    #[serde(default)]
    pub reason: String,
    /// "Cuéntanos más", at most 1,000 characters once trimmed; it may be empty or absent.
    #[serde(default)]
    pub text: String,
    /// The address the Operator may reply to; it may be empty or absent.
    #[serde(default)]
    pub reply_address: String,
    /// A honeypot, a field a person never sees or reaches. A form that fills it is answered as
    /// a Report the site received, and is discarded. Named for what a script fills in by
    /// reflex; the site's own "¿Dónde se usa?" field is unrelated.
    #[serde(default)]
    pub website: String,
}
