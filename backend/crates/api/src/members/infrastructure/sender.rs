use std::sync::{Arc, Mutex, PoisonError};

use domain::members::application::{LoginCodeSender, SenderError};
use domain::members::{EmailAddress, LoginCode};

use super::ses::{InvalidSesSettings, SesSender};
use crate::platform::config::LoginCodeSenderConfig;

/// What carries a **Login code** to an address: the adapter of the `domain` crate's
/// `LoginCodeSender` port (ADR 0012).
///
/// An enum that implements the port by matching on itself, so `AppState` names one type and
/// nothing is `dyn`.
#[derive(Clone)]
pub enum SenderAdapter {
    /// Emails the code through Amazon SES (ADR 0016). Production's.
    Ses(Arc<SesSender>),
    /// Writes the address and the code to the log instead of emailing them, so local
    /// development needs no AWS credentials.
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

/// The **Login codes** a test's app was asked to send, in the order it was asked.
///
/// Clones share what they record, so a test keeps one and hands the other to `AppState`.
#[derive(Clone, Default)]
pub struct RecordingSender {
    sent: Arc<Mutex<Vec<(String, String)>>>,
}

impl RecordingSender {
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
