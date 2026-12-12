//! The emails to the **Operator** (spec #202). They are product copy, so they are Spanish, and
//! plain text, as the **Login code** email is.

use domain::members::application::OperatorEmail;

/// An email to the Operator as the adapter writes it.
pub(super) struct Written {
    pub(super) subject: String,
    pub(super) body: String,
    /// Where the Operator's answer goes, when someone other than the site should get it.
    pub(super) reply_to: Option<String>,
}

pub(super) fn write(email: &OperatorEmail) -> Written {
    match email {
        OperatorEmail::Test => Written {
            subject: "Prueba del correo al Operador".to_owned(),
            body: "Este es un correo de prueba de Problem Repository. Lo envió el comando \
                   `backend operator email-test` para comprobar que los reportes y los avisos \
                   del sitio llegan a este buzón. No hace falta responderlo."
                .to_owned(),
            reply_to: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_email_says_what_it_proves_and_asks_for_no_answer() {
        let written = write(&OperatorEmail::Test);

        assert_eq!(written.subject, "Prueba del correo al Operador");
        assert_eq!(
            written.body,
            "Este es un correo de prueba de Problem Repository. Lo envió el comando `backend \
             operator email-test` para comprobar que los reportes y los avisos del sitio llegan \
             a este buzón. No hace falta responderlo."
        );
        assert_eq!(written.reply_to, None);
    }
}
