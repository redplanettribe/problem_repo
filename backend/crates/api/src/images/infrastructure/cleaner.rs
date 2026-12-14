use std::io::Cursor;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use domain::images::application::{CleanedImage, CleanedJpeg, Cleaner, CleaningRefusal};
use domain::images::{
    AVATAR_SIDE, FILE_BYTES_MAX, IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE, PIXELS_MAX, fit_within,
};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageError, ImageFormat, ImageReader};

use super::decode_queue::DecodeQueue;

/// The most the decoder may allocate, the decoded picture included: just above the 150 MB a
/// picture of 50 megapixels takes decoded in RGB, and the 200 MB it takes with its
/// transparency. A picture of 16 bits a channel near the megapixels is refused by it.
const DECODER_ALLOCATION_MAX: u64 = 200 * 1024 * 1024;

/// The quality the kept JPEGs are encoded at (spec #281).
const JPEG_QUALITY: u8 = 82;

/// What scales a picture down: sharper than a plain average, and cheaper than Lanczos on a
/// picture of 50 megapixels.
const FILTER: FilterType = FilterType::CatmullRom;

/// The cleaner of the `domain` crate's `Cleaner` port, with the `image` crate: a file is
/// decoded as the JPEG, PNG or WebP its bytes say it is, turned upright by its EXIF
/// orientation, flattened onto white, scaled and encoded again as a JPEG, which carries no
/// metadata, so the location a phone wrote into a photo is gone by construction (ADR 0024).
///
/// One file is decoded at a time, in a blocking task. Clones share the line files wait in,
/// so the process keeps one cleaner.
#[derive(Clone, Default)]
pub struct JpegCleaner {
    queue: DecodeQueue,
}

impl JpegCleaner {
    /// A cleaner with its own line.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `versions` on `file` decoded, once the file has passed the checks that need no
    /// decoding and found its turn in the line; and how long the decoding and `versions` took,
    /// when the file got that far.
    async fn clean<T: Send + 'static>(
        &self,
        file: Vec<u8>,
        versions: fn(DynamicImage) -> Result<T, CleaningRefusal>,
    ) -> (Result<T, CleaningRefusal>, Option<Duration>) {
        if file.len() > FILE_BYTES_MAX {
            return (Err(CleaningRefusal::TooHeavy), None);
        }
        let timed = self
            .queue
            .run(move || {
                let started = Instant::now();
                let cleaned = decoded(&file).and_then(versions);
                Ok((cleaned, started.elapsed()))
            })
            .await;
        match timed {
            Ok((cleaned, took)) => (cleaned, Some(took)),
            Err(refusal) => (Err(refusal), None),
        }
    }
}

impl Cleaner for JpegCleaner {
    async fn clean_image(&self, file: Vec<u8>) -> Result<CleanedImage, CleaningRefusal> {
        self.clean(file, image_versions).await.0
    }

    async fn clean_avatar(&self, file: Vec<u8>) -> Result<CleanedJpeg, CleaningRefusal> {
        self.clean(file, avatar).await.0
    }
}

/// What a log line says of one file cleaned: never its name, nor anything the **Member** typed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cleaning {
    /// How many bytes the file had.
    pub bytes_in: usize,
    /// How many bytes the versions kept of it have together; 0 when it was refused.
    pub bytes_out: usize,
    /// How long decoding it and making the versions took; `None` when it was refused before.
    pub decode_time: Option<Duration>,
}

/// A [`JpegCleaner`] that remembers what it did with the file it was handed, so that the route
/// can say it in the upload's log line. One is made for each upload.
pub struct MeasuredCleaner<'a> {
    cleaner: &'a JpegCleaner,
    cleaning: Mutex<Option<Cleaning>>,
}

impl<'a> MeasuredCleaner<'a> {
    #[must_use]
    pub const fn new(cleaner: &'a JpegCleaner) -> Self {
        Self {
            cleaner,
            cleaning: Mutex::new(None),
        }
    }

    /// What it did with the file it was handed, or `None` when it was handed none, as when the
    /// upload was refused before cleaning.
    pub fn cleaning(&self) -> Option<Cleaning> {
        *self.cleaning.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn remember(&self, cleaning: Cleaning) {
        *self.cleaning.lock().unwrap_or_else(PoisonError::into_inner) = Some(cleaning);
    }
}

impl Cleaner for MeasuredCleaner<'_> {
    async fn clean_image(&self, file: Vec<u8>) -> Result<CleanedImage, CleaningRefusal> {
        let bytes_in = file.len();
        let (cleaned, decode_time) = self.cleaner.clean(file, image_versions).await;
        let bytes_out = cleaned.as_ref().map_or(0, |cleaned| {
            cleaned.large.bytes.len() + cleaned.small.bytes.len()
        });
        self.remember(Cleaning {
            bytes_in,
            bytes_out,
            decode_time,
        });
        cleaned
    }

    async fn clean_avatar(&self, file: Vec<u8>) -> Result<CleanedJpeg, CleaningRefusal> {
        let bytes_in = file.len();
        let (cleaned, decode_time) = self.cleaner.clean(file, avatar).await;
        let bytes_out = cleaned.as_ref().map_or(0, |cleaned| cleaned.bytes.len());
        self.remember(Cleaning {
            bytes_in,
            bytes_out,
            decode_time,
        });
        cleaned
    }
}

/// The picture `file` holds, upright and opaque. Its format is told from its bytes alone, and
/// its size is read from its header and judged before a pixel is decoded.
fn decoded(file: &[u8]) -> Result<DynamicImage, CleaningRefusal> {
    let format = image::guess_format(file).map_err(|_| CleaningRefusal::Unreadable)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    ) {
        return Err(CleaningRefusal::Unreadable);
    }
    let mut reader = ImageReader::with_format(Cursor::new(file), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(DECODER_ALLOCATION_MAX);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().map_err(refusal)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > PIXELS_MAX {
        return Err(CleaningRefusal::TooHeavy);
    }
    // The decoder's limits bound what it allocates beside the picture; the picture itself is
    // counted here, as `ImageReader::decode` would, since a deep picture under the megapixels
    // may still take more than the limit decoded.
    limits.reserve(decoder.total_bytes()).map_err(refusal)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).map_err(refusal)?;
    picture.apply_orientation(orientation);
    Ok(on_white(picture))
}

/// A decoder's error as the refusal it means: past the decoder's limits is too heavy, and
/// anything else a file that cannot be read.
fn refusal(error: ImageError) -> CleaningRefusal {
    match error {
        ImageError::Limits(_) => CleaningRefusal::TooHeavy,
        _ => CleaningRefusal::Unreadable,
    }
}

/// `picture` flattened onto white where it is transparent, since a JPEG has no transparency
/// and its transparent pixels may hold any colour, black most often.
fn on_white(picture: DynamicImage) -> DynamicImage {
    if !picture.color().has_alpha() {
        return picture;
    }
    let mut pixels = picture.into_rgba8();
    for pixel in pixels.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let over_white = |channel: u8| {
            let opaque = u16::from(channel) * u16::from(alpha);
            let white = 255 * u16::from(255 - alpha);
            u8::try_from((opaque + white + 127) / 255).unwrap_or(u8::MAX)
        };
        pixel.0 = [
            over_white(red),
            over_white(green),
            over_white(blue),
            u8::MAX,
        ];
    }
    DynamicImage::ImageRgba8(pixels)
}

fn image_versions(picture: DynamicImage) -> Result<CleanedImage, CleaningRefusal> {
    let large = scaled(picture, IMAGE_LARGE_SIDE);
    let small = scaled(large.clone(), IMAGE_SMALL_SIDE);
    Ok(CleanedImage {
        large: jpeg(&large)?,
        small: jpeg(&small)?,
    })
}

/// `picture` at most `longest_side` on its longest side, never enlarged.
fn scaled(picture: DynamicImage, longest_side: u32) -> DynamicImage {
    let (width, height) = fit_within(picture.width(), picture.height(), longest_side);
    if (width, height) == picture.dimensions() {
        return picture;
    }
    picture.resize_exact(width, height, FILTER)
}

/// The square taken from the centre of `picture`, scaled to the side an **Avatar** is kept at.
fn avatar(picture: DynamicImage) -> Result<CleanedJpeg, CleaningRefusal> {
    jpeg(&picture.resize_to_fill(AVATAR_SIDE, AVATAR_SIDE, FILTER))
}

/// `picture` encoded as a JPEG, which holds its pixels and nothing else.
fn jpeg(picture: &DynamicImage) -> Result<CleanedJpeg, CleaningRefusal> {
    let pixels = picture.to_rgb8();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
        .encode_image(&pixels)
        .map_err(|error| {
            tracing::error!(%error, "encoding a cleaned picture failed");
            CleaningRefusal::Unreadable
        })?;
    Ok(CleanedJpeg {
        bytes,
        width: pixels.width(),
        height: pixels.height(),
    })
}
