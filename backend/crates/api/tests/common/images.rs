//! **Images** and **Avatars**: the forms that send one, the pictures the tests send and what the
//! site's store holds.

use api::StoreAdapter;
use axum::body::Body;
use axum::http::{Method, Request, header};
use domain::images::application::ObjectStore;
use sqlx::PgPool;

use super::{
    BOUNDARY, LoggedIn, NODE_PEER, OnTheSite, Site, TestResponse, from_the_site, multipart_type,
};

/// A browser on the site sending a form that holds a picture to `uri`, with `body` as
/// [`image_form`] or [`avatar_form`] writes it and `cookie` as its `Cookie` header, or none
/// for nobody.
pub async fn upload(
    on: &impl OnTheSite,
    uri: &str,
    body: Vec<u8>,
    cookie: Option<&str>,
) -> TestResponse {
    on.site()
        .send_from(NODE_PEER, uploading(uri, body, cookie))
        .await
}

/// The request [`upload`] sends, for a test that sends it itself, such as in pieces.
pub fn uploading(uri: &str, body: impl Into<Body>, cookie: Option<&str>) -> Request<Body> {
    let mut request =
        from_the_site(Method::POST, uri).header(header::CONTENT_TYPE, multipart_type());
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(body.into()).unwrap()
}

/// `member` adds an **Image** to the post at `post`, such as `/api/v1/problems/1`, with `body` as
/// [`image_form`] writes it.
pub async fn add_image_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    post: &str,
    body: Vec<u8>,
) -> TestResponse {
    upload(on, &format!("{post}/images"), body, Some(&member.cookie)).await
}

/// `member` sets their **Avatar** on `/perfil`, with `body` as [`avatar_form`] writes it.
pub async fn set_avatar_as(on: &impl OnTheSite, member: &LoggedIn, body: Vec<u8>) -> TestResponse {
    upload(on, "/api/v1/me/avatar", body, Some(&member.cookie)).await
}

/// Gives `member` the **Avatar** keyed `key`, with no object in the store and no upload logged:
/// setting one stores both.
pub async fn with_avatar(pool: &PgPool, member: &LoggedIn, key: &str) {
    sqlx::query("UPDATE members SET avatar_key = $1 WHERE id = $2")
        .bind(key)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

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
