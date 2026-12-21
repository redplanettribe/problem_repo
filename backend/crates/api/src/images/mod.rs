//! **Images** and **Avatars**: the pictures a **Member** attaches to a post or shows on their
//! **Public page** (GLOSSARY.md). Their bytes are kept in a store the API alone reads and
//! writes (ADR 0024): the adapters of the `domain` crate's `ObjectStore` port, one of which
//! `IMAGE_STORE` selects, and the adapter of its `Cleaner` port, which makes the JPEGs that are
//! kept of a file. A **Member** adds an **Image** to a **Problem** or a **Solution** they posted,
//! and deletes one, through the routes here; they sit under the Problems' and under the
//! Solutions' in `app.rs`, since an **Image** hangs from a post of either kind, and both kinds'
//! hand to the one use case. The reads of a **Problem** and of a **Solution** take the
//! **Images** they list, and their DTOs, from here. The
//! addresses an **Image** is fetched from sit under `/api/v1/images`, named by its key alone.
//!
//! The Members feature, whose use cases set and remove an **Avatar**, takes the store, the
//! cleaner and the log of uploads from here. The hourly cleanup's step here deletes the objects
//! no row points at and prunes the log of uploads; `backend image remove` erases one **Image**
//! for a maintainer, and `backend image reconcile` drops the rows whose picture a restore left
//! without its objects. The local stack's sample pictures are seeded from here too.

mod cleanup;
mod http;
mod infrastructure;
mod operator;
mod seed;

pub use cleanup::clean_up;

pub use http::{ImageAddingResponse, ImageResponse, routes, serving_routes, solution_routes};
pub use infrastructure::{
    Cleaning, DirectoryStore, ImageReadModel, InvalidBucketSettings, JpegCleaner, MeasuredCleaner,
    MemoryStore, PgImageRepository, StoreAdapter, UploadKind, avatar_change_cap_reached,
    image_upload_cap_reached, images_of, judge_upload, log_upload,
};
pub use operator::{
    ImageCommandError, ImageToRemove, ReconcileCommandError, UnreadableImageCommand,
    reconcile_images, remove_image_by_key,
};
pub use seed::{SeedPicturesError, SeededPictures, seed_pictures};
