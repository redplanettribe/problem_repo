//! **Images** and **Avatars**: the forms that send one, the pictures the tests send and what the
//! site's store holds.

use api::StoreAdapter;
use domain::images::application::ObjectStore;

use super::{BOUNDARY, Site};

/// The key of every object `site`'s store holds, in order.
pub async fn stored_keys(site: &Site) -> Vec<String> {
    let store = StoreAdapter::Memory(site.images.clone());
    let mut keys: Vec<String> = store
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|object| object.key)
        .collect();
    keys.sort();
    keys
}

/// The body a browser sends for the form that adds an **Image**: `description`, then `file`
/// as a file called `file_name`, as the form orders them.
pub fn image_form(description: &str, file_name: &str, file: &[u8]) -> Vec<u8> {
    let mut body = image_form_up_to_the_file(description, file_name);
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// What comes before the file's bytes in [`image_form`]; with only part of a file after it, a
/// body Next.js cut short above 10 MiB.
pub fn image_form_up_to_the_file(description: &str, file_name: &str) -> Vec<u8> {
    format!(
        "--{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"description\"\r\n\r\n\
         {description}\r\n\
         --{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes()
}

/// The body a browser sends for the form on `/perfil` that sets the **Avatar**: `file` alone,
/// as a file called `file_name`.
pub fn avatar_form(file_name: &str, file: &[u8]) -> Vec<u8> {
    let mut body = format!(
        "--{BOUNDARY}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\n\
         Content-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// The file `name` of `tests/pictures/`, described in its README.md.
pub fn picture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/pictures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}
