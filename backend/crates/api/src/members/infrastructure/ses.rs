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
            Ok(Ok((status, _))) if status.is_success() => Ok(()),
            Ok(Ok((status, body))) => {
                let body = String::from_utf8_lossy(&body);
                tracing::error!(status = status.as_u16(), %body, "SES did not accept the email");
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

    /// The status and the body SES answers `request` with.
    async fn answer_to(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<(StatusCode, Bytes), Box<dyn std::error::Error + Send + Sync>> {
        let response = self.client.request(request).await?;
        let status = response.status();
        let body = response.into_body().collect().await?.to_bytes();
        Ok((status, body))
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
        let received = Received::default();
        let keep = received.clone();
        let stand_in = Router::new().route(
            SEND_EMAIL_PATH,
            post(move |headers: HeaderMap, body: String| async move {
                let email = serde_json::from_str(&body).unwrap();
                keep.lock().unwrap().push((headers, email));
                (status, r#"{"message":"the stand-in's answer"}"#)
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
