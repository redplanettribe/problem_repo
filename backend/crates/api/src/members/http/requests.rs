use serde::Deserialize;
use utoipa::ToSchema;

/// What the form on `/entrar` posts to ask for a Login code.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginCodeForm {
    /// The email address to send the Login code to, as the person typed it. A form without
    /// the field is answered like one whose address is not valid.
    #[serde(default)]
    pub email: String,
}

/// What the form on `/entrar/codigo` posts to log in with a Login code.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TypedLoginCodeForm {
    /// The Login code as the person typed it. A form without the field is answered like one
    /// whose code is not 6 digits.
    #[serde(default)]
    pub code: String,
}
