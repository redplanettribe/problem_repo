//! AWS Signature Version 4: how a request proves to AWS which access key made it.
//!
//! Written here rather than taken from the AWS SDK, which would bring some hundred crates to
//! sign the few requests this API makes (ADR 0016): SES's `SendEmail`, and S3's, which carry a
//! query string and sign `x-amz-content-sha256`.

use std::fmt::Write as _;

use hmac::digest::InvalidLength;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::{Digest as _, Sha256};
use time::OffsetDateTime;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// The access key a request is signed with.
pub(crate) struct Credentials<'a> {
    /// The key's ID, which the `Authorization` header names.
    pub access_key_id: &'a str,
    /// The key's secret, which derives the signing key and never travels.
    pub secret_access_key: &'a str,
}

/// What of a request is signed.
pub(crate) struct SignedRequest<'a> {
    /// The HTTP method, in uppercase.
    pub method: &'a str,
    /// The path, already as the URI carries it: encoded once and never normalised, as S3 wants
    /// it and SES takes it.
    pub path: &'a str,
    /// The parameters of the query string, unencoded, in any order; empty when it has none.
    /// The URI must carry them as [`canonical_query_string`] writes them.
    pub query: &'a [(&'a str, &'a str)],
    /// Every header that is signed, with its name in lowercase, sorted by name. It must hold
    /// `host` and `x-amz-date`, the latter as [`amz_date`] writes `now`; S3 also wants
    /// `x-amz-content-sha256`, as [`payload_hash`] writes it for `body`.
    pub headers: &'a [(&'a str, &'a str)],
    /// The body exactly as it is sent; empty when there is none.
    pub body: &'a [u8],
    /// The region the key is scoped to: SES's AWS region, or `auto` for R2.
    pub region: &'a str,
    /// The name the service signs under: `ses`, or `s3` for the bucket.
    pub service: &'a str,
}

/// `now` as the `x-amz-date` header carries it: `20150830T123600Z`.
pub(crate) fn amz_date(now: OffsetDateTime) -> String {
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
pub(crate) fn authorization(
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

/// The query string of `parameters` as SigV4 signs it: each name and value percent-encoded,
/// sorted by name and then by value, joined with `&`. Empty when there are no parameters.
pub(crate) fn canonical_query_string(parameters: &[(&str, &str)]) -> String {
    let mut encoded = parameters
        .iter()
        .map(|(name, value)| (uri_encode(name), uri_encode(value)))
        .collect::<Vec<_>>();
    encoded.sort();
    encoded
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// The hash of `body` that the request signs, and that S3 also wants in
/// `x-amz-content-sha256`.
pub(crate) fn payload_hash(body: &[u8]) -> String {
    hex(&Sha256::digest(body))
}

/// Every byte but the unreserved characters, as `%XX` in uppercase; a space is `%20`, never `+`.
pub(crate) fn uri_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// The request in the one form both sides hash.
fn canonical_request(request: &SignedRequest<'_>, signed_headers: &str) -> String {
    let mut canonical = format!(
        "{}\n{}\n{}\n",
        request.method,
        request.path,
        canonical_query_string(request.query)
    );
    for (name, value) in request.headers {
        // Writing to a `String` cannot fail.
        let _ = writeln!(canonical, "{name}:{}", value.trim());
    }
    let _ = write!(
        canonical,
        "\n{signed_headers}\n{}",
        payload_hash(request.body)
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
            query: &[],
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

    /// The signature of the test suite's `get-vanilla` request with `query` in its URI.
    fn test_suite_signature(query: &[(&str, &str)]) -> String {
        let request = SignedRequest {
            method: "GET",
            path: "/",
            query,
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
        header
            .rsplit_once("Signature=")
            .map(|(_, signature)| signature.to_owned())
            .unwrap()
    }

    #[test]
    fn query_parameters_are_signed_sorted_by_name() {
        // `get-vanilla-query-order-key-case` of the Signature Version 4 test suite.
        let signature = test_suite_signature(&[("Param2", "value2"), ("Param1", "value1")]);

        assert_eq!(
            signature,
            "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500"
        );
    }

    #[test]
    fn unreserved_characters_of_a_query_are_signed_as_they_are() {
        // `get-vanilla-query-unreserved` of the Signature Version 4 test suite.
        let unreserved = "-._~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

        let signature = test_suite_signature(&[(unreserved, unreserved)]);

        assert_eq!(
            signature,
            "9c3e54bfcdf0b19771a7f523ee5669cdf59bc7cc0884027167c21bb143a40197"
        );
    }

    #[test]
    fn a_query_outside_ascii_is_signed_percent_encoded_as_utf_8() {
        // `get-vanilla-utf8-query` of the Signature Version 4 test suite.
        let signature = test_suite_signature(&[("\u{1234}", "bar")]);

        assert_eq!(
            signature,
            "2cdec8eed098649ff3a119c94853b13c643bcf08f8b0a1d91e12c9027818dd04"
        );
    }

    #[test]
    fn an_s3_list_is_signed_as_the_s3_documentation_signs_it() {
        // "GET Bucket (List Objects)" of "Signature Calculations for the Authorization Header:
        // Transferring Payload in a Single Chunk", whose secret key differs from the test
        // suite's by one character.
        let empty_body_hash = payload_hash(b"");
        let request = SignedRequest {
            method: "GET",
            path: "/",
            query: &[("prefix", "J"), ("max-keys", "2")],
            headers: &[
                ("host", "examplebucket.s3.amazonaws.com"),
                ("x-amz-content-sha256", &empty_body_hash),
                ("x-amz-date", "20130524T000000Z"),
            ],
            body: b"",
            region: "us-east-1",
            service: "s3",
        };
        let credentials = Credentials {
            access_key_id: "AKIAIOSFODNN7EXAMPLE",
            secret_access_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        };

        let header =
            authorization(&request, &credentials, datetime!(2013-05-24 00:00:00 UTC)).unwrap();

        assert_eq!(
            empty_body_hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            header,
            "AWS4-HMAC-SHA256 \
             Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;x-amz-content-sha256;x-amz-date, \
             Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
        );
    }

    #[test]
    fn a_paged_list_of_the_bucket_is_signed_with_its_parameters_sorted_and_encoded() {
        // Values fixed here, in R2's region and service, with a query that needs both sorting
        // and encoding. The signature was checked against a separate implementation of the
        // signing process written with Python's `hmac`, `hashlib` and `urllib.parse.quote`.
        let query = [
            ("prefix", "problems/12 \u{f1}/"),
            ("list-type", "2"),
            ("continuation-token", "1/x+y="),
            ("max-keys", "1000"),
        ];
        let empty_body_hash = payload_hash(b"");
        let request = SignedRequest {
            method: "GET",
            path: "/problem-repo-images",
            query: &query,
            headers: &[
                ("host", "example.r2.cloudflarestorage.com"),
                ("x-amz-content-sha256", &empty_body_hash),
                ("x-amz-date", "20261213T101500Z"),
            ],
            body: b"",
            region: "auto",
            service: "s3",
        };
        let credentials = Credentials {
            access_key_id: "AKIDEXAMPLE",
            secret_access_key: EXAMPLE_SECRET,
        };

        let header =
            authorization(&request, &credentials, datetime!(2026-12-13 10:15:00 UTC)).unwrap();

        assert_eq!(
            canonical_query_string(&query),
            "continuation-token=1%2Fx%2By%3D&list-type=2&max-keys=1000\
             &prefix=problems%2F12%20%C3%B1%2F"
        );
        assert_eq!(
            header,
            "AWS4-HMAC-SHA256 \
             Credential=AKIDEXAMPLE/20261213/auto/s3/aws4_request, \
             SignedHeaders=host;x-amz-content-sha256;x-amz-date, \
             Signature=2886ea315db9e37fe41d939f05bcc0ba58128fda3435afd0dce57abf5321488f"
        );
    }

    #[test]
    fn no_parameters_make_an_empty_query_string() {
        assert_eq!(canonical_query_string(&[]), "");
    }

    #[test]
    fn the_date_is_written_in_utc_whatever_offset_the_clock_reads() {
        let now = datetime!(2015-08-30 07:36:00 -5);

        assert_eq!(amz_date(now), "20150830T123600Z");
    }
}
