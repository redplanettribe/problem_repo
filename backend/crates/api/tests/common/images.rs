//! **Images** and **Avatars**: arranging each, with its objects or without them, and the log of
//! uploads; the forms that send one, the pictures the tests send and what the site's store holds;
//! erasing an Image as a maintainer; and the email that tells the **Operator** a cap is filled.
//!
//! A row is stored by the adapter that stores one a **Member** sends. SQL is left only for an
//! **Image** whose objects the store lacks, which production never makes, and for uploads logged
//! with no picture.

use api::{
    EmailToOperator, ImageCommandError, ImageToRemove, PgImageRepository, PgMemberRepository,
    StoreAdapter, remove_image_by_key,
};
use axum::body::Body;
use axum::http::{Method, Request, header};
use domain::images::application::{ImageRepository, ObjectStore};
use domain::images::{self, ImageKey};
use domain::members::AvatarKey;
use domain::members::application::AvatarRepository;
use domain::problems::{PostKind, PostNumber};
use sqlx::{PgExecutor, PgPool};
use time::{Duration, OffsetDateTime};

use super::block_list_key;
use super::problems::caps_refusing_nothing;
use super::{
    BOUNDARY, LoggedIn, NODE_PEER, OnTheSite, Site, TestResponse, count, from_the_site,
    multipart_type,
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

/// What `backend image remove --key <key>` runs, with `site`'s store: the **Post** the **Image** was
/// on, or the command's refusal.
pub async fn erase_image(site: &Site, key: &str) -> Result<PostNumber, ImageCommandError> {
    let image = ImageToRemove::read(key).unwrap();
    let store = StoreAdapter::Memory(site.images.clone());
    remove_image_by_key(&site.pool, &store, &image).await
}

/// An **Image** a test arranges: its key, what it shows and when it was added. With no
/// description, 1600 by 1200 pixels and added just now unless the test says otherwise.
#[derive(Debug, Clone)]
pub struct NewImage {
    image: images::NewImage,
    added_at: OffsetDateTime,
}

impl NewImage {
    /// An **Image** keyed `key`, as its address carries it.
    pub fn keyed(key: &str) -> Self {
        Self {
            image: images::NewImage {
                key: ImageKey::parse(key).unwrap(),
                description: None,
                width: 1600,
                height: 1200,
            },
            added_at: OffsetDateTime::now_utc(),
        }
    }

    /// Described as `description`.
    pub fn described(mut self, description: &str) -> Self {
        self.image.description = Some(description.to_owned());
        self
    }

    /// Added `ago` before now.
    pub fn added_ago(mut self, ago: Duration) -> Self {
        self.added_at = OffsetDateTime::now_utc() - ago;
        self
    }

    /// Added at the moment `at`.
    pub const fn added_at(mut self, at: OffsetDateTime) -> Self {
        self.added_at = at;
        self
    }
}

/// Adds `image` to `post`, which `poster` posted, with its two objects in `site`'s store, through
/// the adapter production adds one with: so its upload is logged and `post` is marked edited. The
/// caps in force refuse nothing; what the adapter refuses besides, such as a **Hidden** post or
/// one that holds three, fails the test.
pub async fn with_image(site: &Site, poster: &LoggedIn, post: PostNumber, image: NewImage) {
    let NewImage { image, added_at } = image;
    with_object(site, &image.key.large_object()).await;
    with_object(site, &image.key.small_object()).await;
    PgImageRepository::new(&site.pool)
        .add(
            post,
            poster.member.id(),
            &image,
            added_at,
            &caps_refusing_nothing(added_at),
        )
        .await
        .unwrap()
        .unwrap();
}

/// Stores on `executor`, a pool or a transaction, the row of `image` on `post` and no object, as
/// a database restored from before they were deleted holds it: a state production never makes, since
/// an upload stores the objects first. The row is all it writes, unlike the adapter: no upload is
/// logged and `post` is not marked edited, so it may be anyone's, **Hidden** or posted by nobody.
pub async fn with_image_the_store_lacks(
    executor: impl PgExecutor<'_>,
    post: PostNumber,
    image: NewImage,
) {
    let statement = match post.kind {
        PostKind::Problem => {
            "INSERT INTO problem_images (key, problem_id, description, width, height, added_at)
             SELECT $2, id, $3, $4, $5, $6 FROM problems WHERE number = $1"
        }
        PostKind::Solution => {
            "INSERT INTO problem_images (key, solution_id, description, width, height, added_at)
             SELECT $2, id, $3, $4, $5, $6 FROM solutions WHERE number = $1"
        }
    };
    let NewImage { image, added_at } = image;
    let stored = sqlx::query(statement)
        .bind(post.number)
        .bind(image.key.as_str())
        .bind(image.description)
        .bind(i64::from(image.width))
        .bind(i64::from(image.height))
        .bind(added_at)
        .execute(executor)
        .await
        .unwrap();
    assert_eq!(stored.rows_affected(), 1, "there is no {post:?}");
}

/// Stores `count` **Images** on `post` added `ago` before now, as
/// [`with_image_the_store_lacks`] stores one, keyed 0, 1 and so on in 32 digits.
pub async fn with_images_the_store_lacks(
    pool: &PgPool,
    post: PostNumber,
    count: u8,
    ago: Duration,
) {
    for place in 0..count {
        let image = NewImage::keyed(&format!("{place:032x}")).added_ago(ago);
        with_image_the_store_lacks(pool, post, image).await;
    }
}

/// Gives `member` the **Avatar** keyed `key`, with its object in `site`'s store, through the
/// adapter that sets one, which logs the upload.
pub async fn with_avatar(site: &Site, member: &LoggedIn, key: &str) {
    with_object(site, &AvatarKey::parse(key).unwrap().object()).await;
    with_avatar_the_store_lacks(&site.pool, member, key).await;
}

/// Gives `member` the **Avatar** keyed `key` as [`with_avatar`] does, its upload logged too, and
/// puts no object in any store, as a database restored from before it was deleted holds it.
pub async fn with_avatar_the_store_lacks(pool: &PgPool, member: &LoggedIn, key: &str) {
    let now = OffsetDateTime::now_utc();
    PgMemberRepository::new(pool, &block_list_key())
        .set_avatar(
            member.member.id(),
            &AvatarKey::parse(key).unwrap(),
            now,
            &caps_refusing_nothing(now),
        )
        .await
        .unwrap()
        .unwrap();
}

/// Puts an object under `key` in `site`'s store, written just now, whether or not a row points
/// at it. Its bytes are no picture.
pub async fn with_object(site: &Site, key: &str) {
    StoreAdapter::Memory(site.images.clone())
        .put(key, b"jpeg".to_vec())
        .await
        .unwrap();
}

/// Logs on `executor`, a pool or a transaction, `count` uploads of `kind` (`image` or `avatar`)
/// by `member`, or by **Members** who left, `ago` before now, as the caps count them, and no
/// picture: a log alone, which no adapter writes.
pub async fn with_uploads(
    executor: impl PgExecutor<'_>,
    member: Option<&LoggedIn>,
    kind: &str,
    count: i32,
    ago: Duration,
) {
    sqlx::query(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at)
         SELECT $1, $2, now() - $3 FROM generate_series(1, $4)",
    )
    .bind(kind)
    .bind(member.map(|member| member.member.id().as_uuid()))
    .bind(ago)
    .bind(count)
    .execute(executor)
    .await
    .unwrap();
}

/// The email that tells the **Operator** an upload filled the site's hourly cap.
pub fn hourly_upload_cap_filled() -> EmailToOperator {
    EmailToOperator {
        from: "avisos@login.example.test".to_owned(),
        to: "operador@example.test".to_owned(),
        subject: "El sitio llegó a su límite de fotos".to_owned(),
        body: "AVISO: el sitio llegó a su límite de 100 fotos subidas en una hora, contando las \
               fotos de los problemas, las imágenes de las soluciones y las fotos de perfil. \
               Nadie puede subir otra hasta que pase ese plazo; publicar, leer y reportar siguen abiertos.\n\
               \n\
               Si es un abuso, puedes bloquear a un Miembro con `backend member block`.\n"
            .to_owned(),
        reply_to: None,
    }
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

/// The bytes `site`'s store holds under `key`, or `None` when it holds no such object.
pub async fn stored(site: &Site, key: &str) -> Option<Vec<u8>> {
    StoreAdapter::Memory(site.images.clone())
        .get(key)
        .await
        .unwrap()
}

/// How many **Images**, of **Posts** of either kind, and how many logged uploads, of **Avatars**
/// too, the database holds.
pub async fn images_and_uploads(pool: &PgPool) -> (i64, i64) {
    (
        count(pool, "problem_images").await,
        count(pool, "picture_uploads").await,
    )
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
