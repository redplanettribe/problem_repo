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
    /// Problems ordered by Votes; or `problema-<number>`, the page of the Problem with that
    /// number, written in digits with no leading zero. It is a code, never an address. Any
    /// other value is ignored, never refused. Without one on the list, the
    /// destination of the login attempt this browser's code replaces is kept, else the home
    /// page.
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
