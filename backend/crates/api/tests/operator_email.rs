//! The email to the **Operator**, as `backend operator email-test` sends it (spec #202).
//!
//! The test reads what was sent from the `Recording` sender; the SES sender's own tests send it
//! to a stand-in for SES.

#![cfg_attr(test, allow(clippy::unwrap_used))]

use api::{
    EmailToOperator, OperatorAddresses, RecordingSender, SenderAdapter, send_operator_email_test,
};

#[tokio::test]
async fn the_email_test_sends_one_email_from_the_configured_address_to_the_operators() {
    let sent = RecordingSender::with_operator(OperatorAddresses {
        from: "avisos@login.example.test".to_owned(),
        to: "privacidad@example.test".to_owned(),
    });

    send_operator_email_test(&SenderAdapter::Recording(sent.clone()))
        .await
        .unwrap();

    assert_eq!(
        sent.sent_to_operator(),
        [EmailToOperator {
            from: "avisos@login.example.test".to_owned(),
            to: "privacidad@example.test".to_owned(),
            subject: "Prueba del correo al Operador".to_owned(),
            body: "Este es un correo de prueba de Problem Repository. Lo envió el comando \
                   `backend operator email-test` para comprobar que los reportes y los avisos \
                   del sitio llegan a este buzón. No hace falta responderlo."
                .to_owned(),
            reply_to: None,
        }]
    );
    assert!(sent.sent().is_empty(), "no Login code was sent");
}
