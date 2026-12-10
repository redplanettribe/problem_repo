//! The email that carries a **Login code** (spec #120). It is product copy, so it is Spanish.

use domain::members::LoginCode;

/// The subject, which shows the code so it can be read from a notification.
pub(super) fn subject(code: LoginCode) -> String {
    format!("Tu código para entrar: {code}")
}

/// The plain-text body.
pub(super) fn body(code: LoginCode) -> String {
    format!(
        "Tu código para entrar en Problem Repository es {code}. Dura 10 minutos y solo sirve \
         en el navegador donde lo pediste. Si no lo pediste, ignora este correo: nadie puede \
         entrar sin el código."
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_subject_shows_the_code() {
        let code = LoginCode::new(123_456).unwrap();

        assert_eq!(subject(code), "Tu código para entrar: 123456");
    }

    #[test]
    fn the_body_says_what_the_code_is_for_how_long_it_lasts_and_that_it_can_be_ignored() {
        let code = LoginCode::new(42).unwrap();

        assert_eq!(
            body(code),
            "Tu código para entrar en Problem Repository es 000042. Dura 10 minutos y solo \
             sirve en el navegador donde lo pediste. Si no lo pediste, ignora este correo: \
             nadie puede entrar sin el código."
        );
    }
}
