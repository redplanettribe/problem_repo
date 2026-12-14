use domain::images::application::StoredObject;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// A longer name is not taken for an error's code: the codes S3 documents are far shorter.
const LONGEST_ERROR_CODE: usize = 64;

/// One page of the bucket's list, as `ListObjectsV2` answers it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ListPage {
    pub objects: Vec<StoredObject>,
    /// The continuation the next page is asked for with; `None` on the last page.
    pub next: Option<String>,
}

impl ListPage {
    /// The page `xml` answers, or `None` when it is not one: an object with no key or no time
    /// it was written, or a truncated page with no continuation, would lose objects silently.
    pub(super) fn read(xml: &[u8]) -> Option<Self> {
        let xml = std::str::from_utf8(xml).ok()?;
        let objects = elements(xml, "Contents")
            .map(|contents| {
                let key = text(first(contents, "Key")?)?;
                let written_at =
                    OffsetDateTime::parse(first(contents, "LastModified")?, &Rfc3339).ok()?;
                Some(StoredObject { key, written_at })
            })
            .collect::<Option<Vec<_>>>()?;
        let next = match first(xml, "IsTruncated")? {
            "true" => Some(text(first(xml, "NextContinuationToken")?)?),
            "false" => None,
            _ => return None,
        };
        Some(Self { objects, next })
    }
}

/// The code an S3 error's `xml` names, such as `NoSuchKey`, without the message that comes
/// with it: only letters and digits, so whatever the answer holds, the log gets a name.
pub(super) fn error_code(xml: &[u8]) -> Option<String> {
    let code = first(std::str::from_utf8(xml).ok()?, "Code")?;
    let is_a_name = !code.is_empty()
        && code.len() <= LONGEST_ERROR_CODE
        && code.bytes().all(|byte| byte.is_ascii_alphanumeric());
    is_a_name.then(|| code.to_owned())
}

/// What lies between each `<name>` and the `</name>` after it. S3 writes these elements with
/// no attributes and never nests one in itself, so no more of XML is needed to find them.
fn elements<'a>(xml: &'a str, name: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let mut rest = xml;
    std::iter::from_fn(move || {
        let start = rest.find(&open)? + open.len();
        let length = rest[start..].find(&close)?;
        let inner = &rest[start..start + length];
        rest = &rest[start + length + close.len()..];
        Some(inner)
    })
}

fn first<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    elements(xml, name).next()
}

/// The text `raw` escapes, or `None` when it names an entity XML does not define.
fn text(raw: &str) -> Option<String> {
    let mut text = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        text.push_str(&rest[..at]);
        let end = at + rest[at..].find(';')?;
        text.push(match &rest[at + 1..end] {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            reference => character(reference)?,
        });
        rest = &rest[end + 1..];
    }
    text.push_str(rest);
    Some(text)
}

/// The character a reference such as `#38` or `#x26` names.
fn character(reference: &str) -> Option<char> {
    let number = reference.strip_prefix('#')?;
    let code = match number.strip_prefix('x') {
        Some(hexadecimal) => u32::from_str_radix(hexadecimal, 16).ok()?,
        None => number.parse().ok()?,
    };
    char::from_u32(code)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::macros::datetime;

    use super::*;

    /// A last page as R2 answers it, after the S3 documentation's `ListObjectsV2` example.
    const LAST_PAGE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
  <Name>problem_repo-images-ab12c</Name>
  <Prefix></Prefix>
  <KeyCount>2</KeyCount>
  <MaxKeys>1000</MaxKeys>
  <IsTruncated>false</IsTruncated>
  <Contents>
    <Key>images/0123456789abcdef0123456789abcdef/1600.jpg</Key>
    <LastModified>2026-12-13T09:15:02.123Z</LastModified>
    <ETag>"9b2cf535f27731c974343645a3985328"</ETag>
    <Size>184320</Size>
    <StorageClass>STANDARD</StorageClass>
  </Contents>
  <Contents>
    <Key>avatars/fedcba9876543210fedcba9876543210.jpg</Key>
    <LastModified>2026-12-12T23:59:59.000Z</LastModified>
    <ETag>"0c7f3d1d1b7c6a2e9ab0e7b5d0c14a5e"</ETag>
    <Size>20480</Size>
    <StorageClass>STANDARD</StorageClass>
  </Contents>
</ListBucketResult>"#;

    #[test]
    fn a_last_page_holds_every_object_with_when_it_was_written_and_no_continuation() {
        let page = ListPage::read(LAST_PAGE.as_bytes()).unwrap();

        assert_eq!(
            page,
            ListPage {
                objects: vec![
                    StoredObject {
                        key: "images/0123456789abcdef0123456789abcdef/1600.jpg".to_owned(),
                        written_at: datetime!(2026-12-13 09:15:02.123 UTC),
                    },
                    StoredObject {
                        key: "avatars/fedcba9876543210fedcba9876543210.jpg".to_owned(),
                        written_at: datetime!(2026-12-12 23:59:59 UTC),
                    },
                ],
                next: None,
            }
        );
    }

    #[test]
    fn a_truncated_page_names_its_continuation() {
        let xml = "<ListBucketResult><IsTruncated>true</IsTruncated>\
            <NextContinuationToken>1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM=</NextContinuationToken>\
            </ListBucketResult>";

        let page = ListPage::read(xml.as_bytes()).unwrap();

        assert_eq!(page.objects, vec![]);
        assert_eq!(
            page.next.as_deref(),
            Some("1ueGcxLPRx1Tr/XYExHnhbYLgveDs2J/wm36Hy4vbOwM=")
        );
    }

    #[test]
    fn a_key_is_read_without_its_escapes() {
        let xml = "<ListBucketResult><IsTruncated>false</IsTruncated><Contents>\
            <Key>a&amp;b &lt;c&gt; &quot;d&quot; &apos;e&apos; &#38;&#x26;</Key>\
            <LastModified>2026-12-13T09:15:02Z</LastModified></Contents></ListBucketResult>";

        let page = ListPage::read(xml.as_bytes()).unwrap();

        assert_eq!(page.objects[0].key, r#"a&b <c> "d" 'e' &&"#);
    }

    #[test]
    fn what_is_not_a_whole_page_is_not_read() {
        for xml in [
            "not XML at all",
            // No IsTruncated, so whether more follows is unknown.
            "<ListBucketResult></ListBucketResult>",
            "<ListBucketResult><IsTruncated>maybe</IsTruncated></ListBucketResult>",
            // Truncated, with nothing to ask the next page with.
            "<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>",
            "<ListBucketResult><IsTruncated>false</IsTruncated><Contents>\
             <LastModified>2026-12-13T09:15:02Z</LastModified></Contents></ListBucketResult>",
            "<ListBucketResult><IsTruncated>false</IsTruncated><Contents>\
             <Key>k</Key><LastModified>yesterday</LastModified></Contents></ListBucketResult>",
            "<ListBucketResult><IsTruncated>false</IsTruncated><Contents>\
             <Key>&nbsp;</Key><LastModified>2026-12-13T09:15:02Z</LastModified></Contents>\
             </ListBucketResult>",
        ] {
            assert_eq!(ListPage::read(xml.as_bytes()), None, "{xml}");
        }
        assert_eq!(ListPage::read(b"\xff\xfe"), None);
    }

    #[test]
    fn an_errors_code_is_the_name_alone() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>"#;

        assert_eq!(error_code(xml.as_bytes()).as_deref(), Some("NoSuchKey"));
        assert_eq!(error_code(b"<Error><Code>No such key</Code></Error>"), None);
        assert_eq!(error_code(b"<Error><Code></Code></Error>"), None);
        assert_eq!(error_code(b"<html>Bad gateway</html>"), None);
        let long = format!("<Error><Code>{}</Code></Error>", "A".repeat(65));
        assert_eq!(error_code(long.as_bytes()), None);
    }
}
