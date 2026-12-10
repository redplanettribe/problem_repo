//! AWS Signature Version 4: how a request proves to AWS which access key made it.
//!
//! Written here rather than taken from the AWS SDK, which would bring some hundred crates to
//! sign the one request this API makes (ADR 0016).

use std::fmt::Write as _;

use hmac::digest::InvalidLength;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};
use time::OffsetDateTime;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// The access key a request is signed with.
pub(super) struct Credentials<'a> {
    pub access_key_id: &'a str,
    pub secret_access_key: &'a str,
}

/// What of a request is signed.
pub(super) struct SignedRequest<'a> {
    pub method: &'a str,
    /// The path, already as the URI carries it. The query string is always empty here.
    pub path: &'a str,
    /// Every header that is signed, with its name in lowercase, sorted by name. It must hold
    /// `host` and `x-amz-date`, the latter as [`amz_date`] writes `now`.
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    pub region: &'a str,
    pub service: &'a str,
}

/// `now` as the `x-amz-date` header carries it: `20150830T123600Z`.
pub(super) fn amz_date(now: OffsetDateTime) -> String {
    let now = now.to_offset(time::UtcOffset::UTC);
    format!(
        "{}T{:02}{:02}{:02}Z",
        date_stamp(now),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// The day of `now`, which scopes the signing key: `20150830`.
fn date_stamp(now: OffsetDateTime) -> String {
    let now = now.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

/// The value of the `Authorization` header that signs `request` at `now`.
///
/// # Errors
///
/// [`InvalidLength`] when HMAC refuses a key, which it does for none: it takes a key of any
/// length.
pub(super) fn authorization(
    request: &SignedRequest<'_>,
    credentials: &Credentials<'_>,
    now: OffsetDateTime,
) -> Result<String, InvalidLength> {
    let signed_headers = request
        .headers
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(";");
    let scope = format!(
        "{}/{}/{}/aws4_request",
        date_stamp(now),
        request.region,
        request.service
    );
    let string_to_sign = format!(
        "{ALGORITHM}\n{}\n{scope}\n{}",
        amz_date(now),
        hex(&Sha256::digest(canonical_request(request, &signed_headers)))
    );
    let key = signing_key(
        credentials.secret_access_key,
        &date_stamp(now),
        request.region,
        request.service,
    )?;
    let signature = hex(&hmac(&key, string_to_sign.as_bytes())?);
    Ok(format!(
        "{ALGORITHM} Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        credentials.access_key_id
    ))
}

/// The request in the one form both sides hash.
fn canonical_request(request: &SignedRequest<'_>, signed_headers: &str) -> String {
    let mut canonical = format!("{}\n{}\n\n", request.method, request.path);
    for (name, value) in request.headers {
        // Writing to a `String` cannot fail.
        let _ = writeln!(canonical, "{name}:{}", value.trim());
    }
    let _ = write!(
        canonical,
        "\n{signed_headers}\n{}",
        hex(&Sha256::digest(request.body))
    );
    canonical
}

/// The key a day's requests to one service in one region are signed with.
fn signing_key(
    secret_access_key: &str,
    date: &str,
    region: &str,
    service: &str,
) -> Result<[u8; 32], InvalidLength> {
    let secret = format!("AWS4{secret_access_key}");
    let date_key = hmac(secret.as_bytes(), date.as_bytes())?;
    let region_key = hmac(&date_key, region.as_bytes())?;
    let service_key = hmac(&region_key, service.as_bytes())?;
    hmac(&service_key, b"aws4_request")
}

fn hmac(key: &[u8], message: &[u8]) -> Result<[u8; 32], InvalidLength> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)?;
    mac.update(message);
    Ok(mac.finalize().into_bytes().into())
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::macros::datetime;

    use super::*;

    /// The secret key AWS uses in its documentation and its Signature Version 4 test suite.
    const EXAMPLE_SECRET: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";

    #[test]
    fn the_signing_key_is_the_one_aws_documents_for_its_example() {
        // "Examples of how to derive a signing key for Signature Version 4".
        let key = signing_key(EXAMPLE_SECRET, "20120215", "us-east-1", "iam").unwrap();

        assert_eq!(
            hex(&key),
            "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d"
        );
    }

    #[test]
    fn a_request_is_signed_as_the_aws_test_suite_signs_it() {
        // `get-vanilla` of the Signature Version 4 test suite.
        let request = SignedRequest {
            method: "GET",
            path: "/",
            headers: &[
                ("host", "example.amazonaws.com"),
                ("x-amz-date", "20150830T123600Z"),
            ],
            body: b"",
            region: "us-east-1",
            service: "service",
        };
        let credentials = Credentials {
            access_key_id: "AKIDEXAMPLE",
            secret_access_key: EXAMPLE_SECRET,
        };

        let header =
            authorization(&request, &credentials, datetime!(2015-08-30 12:36:00 UTC)).unwrap();

        assert_eq!(
            header,
            "AWS4-HMAC-SHA256 \
             Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, \
             SignedHeaders=host;x-amz-date, \
             Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"
        );
    }

    #[test]
    fn the_date_is_written_in_utc_whatever_offset_the_clock_reads() {
        let now = datetime!(2015-08-30 07:36:00 -5);

        assert_eq!(amz_date(now), "20150830T123600Z");
    }
}
