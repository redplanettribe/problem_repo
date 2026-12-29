use serde::Deserialize;
use utoipa::ToSchema;

/// What the form on `/entrar` posts to ask for a Login code.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginCodeForm {
    /// The email address to send the Login code to, as the person typed it. A form without
    /// the field is answered like one whose address is not valid.
    #[serde(default)]
    pub email: String,
    /// Where to return the person to once they are logged in, as the code the login page was
    /// given: `publicar`, the form a Member posts a Problem with; `mas-votados`, the list of
    /// Problems ordered by Votes; `problema-<number>`, the page of the Problem with that
    /// number, written in digits with no leading zero; `solucion-para-<number>`, the block on
    /// that page that proposes a Solution; `solucion-<number>`, the page of the Solution with
    /// that number; `otro-problema-<number>`, the block on that page that says it addresses
    /// another Problem; `publicar-solucion`, the form a Member posts a Solution with from no
    /// Problem's page; `problema-<number>-comentar` or `solucion-<number>-comentar`, the form for
    /// a Comment at the end of that post's thread; or `problema-<number>-comentario-<number>` or
    /// `solucion-<number>-comentario-<number>`, the Comment with the second number. It is a
    /// code, never an address. Any other value is ignored, never refused. Without one on the
    /// list, the destination of the login attempt this browser's code replaces is kept, else the
    /// home page.
    pub destination: Option<String>,
}

/// What the form on `/entrar/codigo` posts to log in with a Login code.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TypedLoginCodeForm {
    /// The Login code as the person typed it. A form without the field is answered like one
    /// whose code is not 6 digits.
    #[serde(default)]
    pub code: String,
}

/// What the form on `/entrar/nombre` posts to turn a Pending login into a Member.
#[derive(Debug, Deserialize, ToSchema)]
pub struct MembershipForm {
    /// The Username as the person typed it. A form without the field is answered like one
    /// whose Username is too short.
    #[serde(default)]
    pub username: String,
    /// The box "Tengo 15 años o más.": present, with any value, when it is ticked, as a
    /// browser posts a checkbox.
    pub is_15_or_older: Option<String>,
    /// The box that accepts the Privacy notice: present, with any value, when it is ticked.
    pub accepts_privacy_notice: Option<String>,
}

/// What the form on `/privacidad/aceptar` posts to accept the Privacy notice in force.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ConsentForm {
    /// The box that accepts the Privacy notice in force: present, with any value, when it is
    /// ticked, as a browser posts a checkbox.
    pub accepts_privacy_notice: Option<String>,
}

/// What the form on `/perfil/dejar` posts to leave the site.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LeaveForm {
    /// The box "Eliminar también mis comentarios": present, with any value, when it is ticked, as
    /// a browser posts a checkbox. Without it the Member's Comments stay, posted by nobody.
    pub remove_comments: Option<String>,
}

/// The form on `/perfil` that sets the **Avatar**: a multipart body with one part.
// Named `AvatarForm` in the API contract. Only the contract reads it: the route reads the part
// as it arrives, which no extractor of a whole form does.
#[derive(ToSchema)]
#[schema(as = AvatarForm)]
#[expect(
    dead_code,
    reason = "it describes the multipart body in the contract; the route reads the part itself"
)]
pub struct AvatarForm {
    /// The picture: a JPEG, a PNG or a WebP, told from its bytes, of at most 8 MB and 50
    /// megapixels, kept as the 256 px square taken from its centre.
    #[schema(value_type = String, content_media_type = "application/octet-stream")]
    file: Vec<u8>,
}
