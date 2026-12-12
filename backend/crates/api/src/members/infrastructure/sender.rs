use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use domain::members::application::{
    LoginCodeSender, OperatorEmail, OperatorEmailSender, SenderError,
};
use domain::members::{EmailAddress, LoginCode};

use super::operator_email;
use super::ses::{InvalidSesSettings, SesSender};
use crate::platform::config::{LoginCodeSenderConfig, OperatorAddresses};

/// What carries a **Login code** to an address, and an email to the **Operator**: the adapter
/// of the `domain` crate's `LoginCodeSender` and `OperatorEmailSender` ports (ADR 0012).
///
/// An enum that implements the port by matching on itself, so `AppState` names one type and
/// nothing is `dyn`.
#[derive(Clone)]
pub enum SenderAdapter {
    /// Emails the code through Amazon SES (ADR 0016). Production's.
    Ses(Arc<SesSender>),
    /// Writes the address and the code, or the email to the Operator, to the log instead of
    /// emailing them, so local development needs no AWS credentials.
    Log,
    /// Keeps what it is asked to send in memory, for tests to read. No configuration selects
    /// it.
    Recording(RecordingSender),
}

impl SenderAdapter {
    /// The sender `LOGIN_CODE_SENDER` asks for.
    ///
    /// # Errors
    ///
    /// [`InvalidSesSettings`] when the SES settings cannot name an SES endpoint.
    pub fn from_config(config: &LoginCodeSenderConfig) -> Result<Self, InvalidSesSettings> {
        match config {
            LoginCodeSenderConfig::Log => Ok(Self::Log),
            LoginCodeSenderConfig::Ses(ses) => Ok(Self::Ses(Arc::new(SesSender::new(ses)?))),
        }
    }
}

impl LoginCodeSender for SenderAdapter {
    async fn send(&self, address: &EmailAddress, code: LoginCode) -> Result<(), SenderError> {
        match self {
            Self::Ses(ses) => ses.send(address, code).await,
            Self::Log => {
                tracing::info!(
                    address = address.as_str(),
                    %code,
                    "a Login code was asked for; LOGIN_CODE_SENDER=log, so it is not emailed"
                );
                Ok(())
            }
            Self::Recording(recording) => {
                recording.record(address, code);
                Ok(())
            }
        }
    }
}

impl OperatorEmailSender for SenderAdapter {
    async fn tell_operator(&self, email: &OperatorEmail) -> Result<(), SenderError> {
        match self {
            Self::Ses(ses) => ses.tell_operator(email).await,
            Self::Log => {
                let written = operator_email::write(email);
                tracing::info!(
                    subject = written.subject,
                    body = written.body,
                    reply_to = written.reply_to,
                    "an email to the Operator; LOGIN_CODE_SENDER=log, so it is not emailed"
                );
                Ok(())
            }
            Self::Recording(recording) => recording.record_to_operator(email),
        }
    }
}

/// The **Login codes** and the emails to the **Operator** a test's app was asked to send, in
/// the order it was asked.
///
/// Clones share what they record, so a test keeps one and hands the other to `AppState`.
#[derive(Clone)]
pub struct RecordingSender {
    sent: Arc<Mutex<Vec<(String, String)>>>,
    operator: OperatorAddresses,
    sent_to_operator: Arc<Mutex<Vec<EmailToOperator>>>,
    refusing_the_operator: Arc<AtomicBool>,
}

/// An email to the **Operator**, as the recording sender keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailToOperator {
    pub from: String,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub reply_to: Option<String>,
}

/// Sends the Operator's email between two addresses no mailbox has.
impl Default for RecordingSender {
    fn default() -> Self {
        Self::with_operator(OperatorAddresses {
            from: "avisos@login.example.test".to_owned(),
            to: "operador@example.test".to_owned(),
        })
    }
}

impl RecordingSender {
    /// A sender whose email to the Operator goes between `operator`'s addresses, as the SES
    /// sender's does between those it is configured with.
    #[must_use]
    pub fn with_operator(operator: OperatorAddresses) -> Self {
        Self {
            sent: Arc::default(),
            operator,
            sent_to_operator: Arc::default(),
            refusing_the_operator: Arc::default(),
        }
    }

    /// Makes every later email to the Operator fail, as SES does when it refuses one, and
    /// records none of them.
    pub fn refuse_emails_to_operator(&self) {
        self.refusing_the_operator.store(true, Ordering::Relaxed);
    }

    fn record_to_operator(&self, email: &OperatorEmail) -> Result<(), SenderError> {
        if self.refusing_the_operator.load(Ordering::Relaxed) {
            tracing::warn!("the recording sender refused an email to the Operator");
            return Err(SenderError);
        }
        let written = operator_email::write(email);
        self.sent_to_operator
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(EmailToOperator {
                from: self.operator.from.clone(),
                to: self.operator.to.clone(),
                subject: written.subject,
                body: written.body,
                reply_to: written.reply_to,
            });
        Ok(())
    }

    /// Every email sent to the Operator.
    #[must_use]
    pub fn sent_to_operator(&self) -> Vec<EmailToOperator> {
        self.sent_to_operator
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, address: &EmailAddress, code: LoginCode) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((address.as_str().to_owned(), code.to_string()));
    }

    /// Every address a code was sent to, with the code's 6 digits.
    #[must_use]
    pub fn sent(&self) -> Vec<(String, String)> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The digits of the last code sent to `address`, if one was.
    #[must_use]
    pub fn last_code_sent_to(&self, address: &str) -> Option<String> {
        self.sent()
            .into_iter()
            .rev()
            .find(|(sent_to, _)| sent_to == address)
            .map(|(_, code)| code)
    }
}
