use std::time::Duration;

use axum::body::Bytes;
use axum::http::{Request, StatusCode, header};
use domain::members::application::SenderError;
use domain::members::{EmailAddress, LoginCode};
use http_body_util::{BodyExt as _, Full};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::json;
use time::OffsetDateTime;

use super::{login_email, sigv4};
use crate::platform::config::SesConfig;

/// The path of the SES API v2 operation that sends one email.
const SEND_EMAIL_PATH: &str = "/v2/email/outbound-emails";

/// The name SES signs requests under.
const SERVICE: &str = "ses";

const JSON: &str = "application/json";

/// How long SES is given to answer. The person is waiting on the form they posted.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The response header SES names the kind of an error in, such as `MessageRejected`.
const ERROR_TYPE_HEADER: &str = "x-amzn-errortype";

/// A longer name is not taken for a kind: the kinds SES documents are far shorter.
const LONGEST_ERROR_KIND: usize = 64;

/// The SES settings name no SES endpoint: `AWS_REGION` is not a region's name.
#[derive(Debug, thiserror::Error)]
#[error("AWS_REGION is not the name of an AWS region: {0}")]
pub struct InvalidSesSettings(String);

/// Sends a **Login code** through the Amazon SES HTTP API (ADR 0016), since Sevalla blocks
/// outbound SMTP (ADR 0012).
pub struct SesSender {
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    /// The scheme and host of the region's SES endpoint.
    origin: String,
    host: String,
    config: SesConfig,
}

impl SesSender {
    /// The sender that reaches SES in `config`'s region over HTTPS.
    ///
    /// # Errors
    ///
    /// [`InvalidSesSettings`] when the region cannot be part of a host name.
    pub fn new(config: &SesConfig) -> Result<Self, InvalidSesSettings> {
        let region = &config.region;
        let is_a_region_name = !region.is_empty()
            && region
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !is_a_region_name {
            return Err(InvalidSesSettings(region.clone()));
        }
        let host = format!("email.{region}.amazonaws.com");
        let connector = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_only()
            .enable_http1()
            .build();
        Ok(Self::reaching(
            format!("https://{host}"),
            host,
            connector,
            config,
        ))
    }

    fn reaching(
        origin: String,
        host: String,
        connector: HttpsConnector<HttpConnector>,
        config: &SesConfig,
    ) -> Self {
        Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
            origin,
            host,
            config: config.clone(),
        }
    }

    /// Hands `code` to SES for delivery to `address`.
    ///
    /// # Errors
    ///
    /// [`SenderError`] when SES could not be reached in time or did not accept the email; why
    /// is logged here.
    pub async fn send(&self, address: &EmailAddress, code: LoginCode) -> Result<(), SenderError> {
        let request = self
            .signed_request(address, code, OffsetDateTime::now_utc())
            .map_err(|error| {
                tracing::error!(error, "cannot build the request to SES");
                SenderError
            })?;
        let answer = tokio::time::timeout(TIMEOUT, self.answer_to(request)).await;
        match answer {
            Ok(Ok(Answer::Accepted)) => Ok(()),
            Ok(Ok(Answer::Refused { status, kind })) => {
                let kind = kind.as_ref().map_or("unreported", ErrorKind::as_str);
                tracing::error!(
                    status = status.as_u16(),
                    kind,
                    "SES did not accept the email"
                );
                Err(SenderError)
            }
            Ok(Err(error)) => {
                tracing::error!(error, "cannot reach SES");
                Err(SenderError)
            }
            Err(_) => {
                tracing::error!("SES did not answer in time");
                Err(SenderError)
            }
        }
    }

    /// The `SendEmail` request for `code`, signed at `now` with the sending key.
    fn signed_request(
        &self,
        address: &EmailAddress,
        code: LoginCode,
        now: OffsetDateTime,
    ) -> Result<Request<Full<Bytes>>, Box<dyn std::error::Error + Send + Sync>> {
        let body = self.email(address, code).to_string();
        let amz_date = sigv4::amz_date(now);
        let authorization = sigv4::authorization(
            &sigv4::SignedRequest {
                method: "POST",
                path: SEND_EMAIL_PATH,
                headers: &[
                    ("content-type", JSON),
                    ("host", &self.host),
                    ("x-amz-date", &amz_date),
                ],
                body: body.as_bytes(),
                region: &self.config.region,
                service: SERVICE,
            },
            &sigv4::Credentials {
                access_key_id: &self.config.access_key_id,
                secret_access_key: &self.config.secret_access_key,
            },
            now,
        )?;
        let request = Request::post(format!("{}{SEND_EMAIL_PATH}", self.origin))
            .header(header::HOST, &self.host)
            .header(header::CONTENT_TYPE, JSON)
            .header("x-amz-date", amz_date)
            .header(header::AUTHORIZATION, authorization)
            .body(Full::new(Bytes::from(body)))?;
        Ok(request)
    }

    /// The email as the SES API v2 `SendEmail` operation takes it.
    fn email(&self, address: &EmailAddress, code: LoginCode) -> serde_json::Value {
        json!({
            "FromEmailAddress": self.config.from,
            "Destination": { "ToAddresses": [address.as_str()] },
            "Content": {
                "Simple": {
                    "Subject": { "Data": login_email::subject(code), "Charset": "UTF-8" },
                    "Body": {
                        "Text": { "Data": login_email::body(code), "Charset": "UTF-8" },
                    },
                },
            },
            "ConfigurationSetName": self.config.configuration_set,
        })
    }

    /// What SES answers `request` with.
    ///
    /// The body stays here: SES names the recipient in the message of some refusals, and the
    /// log of a refused send must not hold a person's email address.
    async fn answer_to(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<Answer, Box<dyn std::error::Error + Send + Sync>> {
        let response = self.client.request(request).await?;
        let status = response.status();
        let in_header = response
            .headers()
            .get(ERROR_TYPE_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(ErrorKind::named_by);
        // Read to its end even when nothing in it is wanted, so the connection can be used again.
        let body = response.into_body().collect().await;
        if status.is_success() {
            body?;
            return Ok(Answer::Accepted);
        }
        // A refusal whose body cannot be read is still a refusal with a status to log.
        let kind = in_header.or_else(|| ErrorKind::in_body(&body.ok()?.to_bytes()));
        Ok(Answer::Refused { status, kind })
    }
}

/// What SES answers an email with, as far as the sender and its log may know it.
enum Answer {
    /// SES took the email for delivery.
    Accepted,
    /// SES did not accept the email.
    Refused {
        status: StatusCode,
        /// `None` when the answer names no kind of error.
        kind: Option<ErrorKind>,
    },
}

/// The kind of error SES reports when it does not accept an email, such as `MessageRejected`:
/// the name of the error's type, without the message that comes with it.
///
/// Only letters and digits, so whatever SES answers, it cannot hold an email address.
#[derive(Debug, PartialEq, Eq)]
struct ErrorKind(String);

impl ErrorKind {
    /// The kind `error_type` names. SES writes it bare, after a namespace
    /// (`com.amazonaws.sesv2#MessageRejected`) or before a URI (`MessageRejected:http://...`).
    fn named_by(error_type: &str) -> Option<Self> {
        let before_the_uri = error_type.split(':').next()?;
        let name = before_the_uri.rsplit('#').next()?;
        let is_a_type_name = !name.is_empty()
            && name.len() <= LONGEST_ERROR_KIND
            && name.bytes().all(|byte| byte.is_ascii_alphanumeric());
        is_a_type_name.then(|| Self(name.to_owned()))
    }

    /// The kind an error's JSON `body` names in `__type`, for an answer without the header.
    fn in_body(body: &[u8]) -> Option<Self> {
        #[derive(serde::Deserialize)]
        struct ErrorBody {
            #[serde(rename = "__type")]
            error_type: String,
        }

        let named: ErrorBody = serde_json::from_slice(body).ok()?;
        Self::named_by(&named.error_type)
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::http::HeaderMap;
    use axum::routing::post;
    use serde_json::Value;
    use time::macros::datetime;
    use tokio::net::TcpListener;

    use super::*;
    use crate::platform::telemetry::{LogFormat, subscriber};

    fn config() -> SesConfig {
        SesConfig {
            region: "us-east-1".to_owned(),
            access_key_id: "AKIDEXAMPLE".to_owned(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".to_owned(),
            from: "codigo@login.example.test".to_owned(),
            configuration_set: "login".to_owned(),
        }
    }

    fn ana() -> EmailAddress {
        EmailAddress::new("ana@correo.com").unwrap()
    }

    fn code() -> LoginCode {
        LoginCode::new(123_456).unwrap()
    }

    /// What a stand-in for SES was sent.
    type Received = Arc<Mutex<Vec<(HeaderMap, Value)>>>;

    /// A sender that reaches a stand-in for SES on this machine, which answers every email
    /// with `status` and keeps what it was sent.
    async fn sender_reaching_a_stand_in(status: StatusCode) -> (SesSender, Received) {
        let body = r#"{"message":"the stand-in's answer"}"#;
        sender_reaching_a_stand_in_that_answers(status, HeaderMap::new(), body).await
    }

    /// As `sender_reaching_a_stand_in`, with the `headers` and the `body` of the answer.
    async fn sender_reaching_a_stand_in_that_answers(
        status: StatusCode,
        headers: HeaderMap,
        body: &'static str,
    ) -> (SesSender, Received) {
        let received = Received::default();
        let keep = received.clone();
        let stand_in = Router::new().route(
            SEND_EMAIL_PATH,
            post(move |sent: HeaderMap, email: String| async move {
                let email = serde_json::from_str(&email).unwrap();
                keep.lock().unwrap().push((sent, email));
                (status, headers, body)
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, stand_in).await });
        let connector = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_or_http()
            .enable_http1()
            .build();
        let host = "email.us-east-1.amazonaws.com".to_owned();
        (
            SesSender::reaching(origin, host, connector, &config()),
            received,
        )
    }

    #[tokio::test]
    async fn the_email_is_posted_to_ses_from_the_configured_address_in_the_configuration_set() {
        let (sender, received) = sender_reaching_a_stand_in(StatusCode::OK).await;

        sender.send(&ana(), code()).await.unwrap();

        let received = received.lock().unwrap();
        let (headers, email) = &received[0];
        assert_eq!(received.len(), 1);
        assert_eq!(headers["content-type"], "application/json");
        assert_eq!(headers["host"], "email.us-east-1.amazonaws.com");
        assert_eq!(email["FromEmailAddress"], "codigo@login.example.test");
        assert_eq!(email["ConfigurationSetName"], "login");
        assert_eq!(
            email["Destination"],
            json!({ "ToAddresses": ["ana@correo.com"] })
        );
        let content = &email["Content"]["Simple"];
        assert_eq!(content["Subject"]["Data"], "Tu código para entrar: 123456");
        let body = content["Body"]["Text"]["Data"].as_str().unwrap();
        assert!(body.starts_with("Tu código para entrar en Problem Repository es 123456."));
        assert_eq!(
            content["Body"].as_object().unwrap().len(),
            1,
            "plain text only"
        );
    }

    #[tokio::test]
    async fn the_request_is_signed_with_the_sending_key_for_ses_in_the_region() {
        let (sender, received) = sender_reaching_a_stand_in(StatusCode::OK).await;

        sender.send(&ana(), code()).await.unwrap();

        let received = received.lock().unwrap();
        let headers = &received[0].0;
        let amz_date = headers["x-amz-date"].to_str().unwrap();
        let authorization = headers["authorization"].to_str().unwrap();
        let credential = format!(
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/{}/us-east-1/ses/aws4_request, \
             SignedHeaders=content-type;host;x-amz-date, Signature=",
            &amz_date[..8]
        );
        assert!(authorization.starts_with(&credential), "{authorization}");
        assert!(!authorization.contains("wJalrXUtnFEMI"), "{authorization}");
    }

    #[test]
    fn the_signature_covers_the_email() {
        let sender = SesSender::new(&config()).unwrap();
        let now = datetime!(2026-12-10 12:00:00 UTC);
        let signature = |code: u32| {
            let code = LoginCode::new(code).unwrap();
            let request = sender.signed_request(&ana(), code, now).unwrap();
            request.headers()["authorization"].clone()
        };

        assert_eq!(signature(123_456), signature(123_456));
        assert_ne!(signature(123_456), signature(123_457));
    }

    #[tokio::test]
    async fn an_email_ses_does_not_accept_is_not_sent() {
        let (sender, _) = sender_reaching_a_stand_in(StatusCode::FORBIDDEN).await;

        let outcome = sender.send(&ana(), code()).await;

        assert_eq!(outcome, Err(SenderError));
    }

    /// Every byte the subscriber writes, shared with the test.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What production's subscriber logs while Ana's email meets a stand-in for SES that
    /// refuses it with `status`, `headers` and `body`.
    async fn log_of_a_refusal(
        status: StatusCode,
        headers: HeaderMap,
        body: &'static str,
    ) -> String {
        let (sender, _) = sender_reaching_a_stand_in_that_answers(status, headers, body).await;
        let log = Log::default();
        let writer = log.clone();
        let _guard =
            tracing::subscriber::set_default(subscriber(LogFormat::Json, "trace", move || {
                writer.clone()
            }));

        let outcome = sender.send(&ana(), code()).await;

        assert_eq!(outcome, Err(SenderError));
        String::from_utf8(log.0.lock().unwrap().clone()).unwrap()
    }

    /// The refusal SES answers for a recipient it may not send to, which names the recipient.
    const NAMES_ANA: &str = r#"{"message":"Email address is not verified. The following identities failed the check in region US-EAST-1: ana@correo.com"}"#;

    #[tokio::test]
    async fn a_refusal_is_logged_with_its_status_and_kind_and_without_what_ses_wrote() {
        let mut headers = HeaderMap::new();
        headers.insert(
            ERROR_TYPE_HEADER,
            "MessageRejected:http://internal.amazon.com/coral/com.amazon.coral.service/"
                .parse()
                .unwrap(),
        );

        let log = log_of_a_refusal(StatusCode::BAD_REQUEST, headers, NAMES_ANA).await;

        assert!(log.contains("SES did not accept the email"), "{log}");
        assert!(log.contains(r#""status":400"#), "{log}");
        assert!(log.contains(r#""kind":"MessageRejected""#), "{log}");
        assert!(!log.contains("ana@correo.com"), "{log}");
        assert!(!log.contains("not verified"), "{log}");
        assert!(!log.contains("internal.amazon.com"), "{log}");
    }

    #[tokio::test]
    async fn a_refusal_without_the_header_is_logged_with_the_kind_its_body_names() {
        let body = r#"{"__type":"com.amazonaws.sesv2#AccountSuspendedException","message":"ana@correo.com cannot be sent to"}"#;

        let log = log_of_a_refusal(StatusCode::BAD_REQUEST, HeaderMap::new(), body).await;

        assert!(
            log.contains(r#""kind":"AccountSuspendedException""#),
            "{log}"
        );
        assert!(!log.contains("ana@correo.com"), "{log}");
    }

    #[tokio::test]
    async fn a_refusal_that_names_no_kind_is_logged_with_its_status_alone() {
        let log = log_of_a_refusal(StatusCode::BAD_REQUEST, HeaderMap::new(), NAMES_ANA).await;

        assert!(log.contains(r#""status":400"#), "{log}");
        assert!(log.contains(r#""kind":"unreported""#), "{log}");
        assert!(!log.contains("ana@correo.com"), "{log}");
    }

    #[tokio::test]
    async fn a_kind_that_is_not_the_name_of_a_type_is_not_logged() {
        let mut headers = HeaderMap::new();
        headers.insert(ERROR_TYPE_HEADER, "ana@correo.com".parse().unwrap());
        let body = r#"{"__type":"Rejected ana@correo.com"}"#;

        let log = log_of_a_refusal(StatusCode::BAD_REQUEST, headers, body).await;

        assert!(log.contains(r#""kind":"unreported""#), "{log}");
        assert!(!log.contains("ana@correo.com"), "{log}");
    }

    #[test]
    fn the_kind_is_the_name_of_the_errors_type() {
        let kind = |error_type| ErrorKind::named_by(error_type).map(|kind| kind.0);

        assert_eq!(
            kind("BadRequestException").as_deref(),
            Some("BadRequestException")
        );
        assert_eq!(
            kind("com.amazonaws.sesv2#TooManyRequestsException").as_deref(),
            Some("TooManyRequestsException")
        );
        assert_eq!(
            kind("MessageRejected:http://internal.amazon.com/").as_deref(),
            Some("MessageRejected")
        );
        assert_eq!(kind(""), None);
        assert_eq!(kind(&"A".repeat(LONGEST_ERROR_KIND + 1)), None);
    }

    #[tokio::test]
    async fn an_email_is_not_sent_when_ses_cannot_be_reached() {
        let (sender, _) = sender_reaching_a_stand_in(StatusCode::OK).await;
        let unreachable = SesSender {
            // The discard port, which nothing listens on.
            origin: "http://127.0.0.1:9".to_owned(),
            ..sender
        };

        let outcome = unreachable.send(&ana(), code()).await;

        assert_eq!(outcome, Err(SenderError));
    }

    #[test]
    fn the_endpoint_is_the_regions_over_https() {
        let sender = SesSender::new(&config()).unwrap();

        assert_eq!(sender.origin, "https://email.us-east-1.amazonaws.com");
    }

    #[test]
    fn a_region_that_cannot_be_part_of_a_host_name_is_refused() {
        for region in ["", "us east 1", "us-east-1.evil.example/", "US-EAST-1"] {
            let config = SesConfig {
                region: region.to_owned(),
                ..config()
            };

            assert!(SesSender::new(&config).is_err(), "{region:?}");
        }
    }
}
