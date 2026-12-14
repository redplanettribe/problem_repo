//! The cleaner, handed the real files in `tests/pictures/` (spec #281, "Cleaning"): what is
//! accepted, the versions kept of it, and that nothing of the file but its pixels is.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use api::JpegCleaner;
use domain::images::application::{CleanedJpeg, Cleaner, CleaningRefusal};
use domain::images::{AVATAR_SIDE, FILE_BYTES_MAX};
use image::{GenericImageView, ImageFormat, Rgb, RgbImage};

fn picture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/pictures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("reading {path}: {error}"))
}

/// Decodes a cleaned version, which must be a JPEG whose size is the one reported.
fn decoded(version: &CleanedJpeg) -> RgbImage {
    assert_eq!(
        image::guess_format(&version.bytes).ok(),
        Some(ImageFormat::Jpeg),
        "a cleaned version is a JPEG"
    );
    let decoded = image::load_from_memory_with_format(&version.bytes, ImageFormat::Jpeg)
        .unwrap_or_else(|error| panic!("decoding a cleaned version: {error}"));
    assert_eq!(decoded.dimensions(), (version.width, version.height));
    decoded.to_rgb8()
}

/// Whether a pixel is near `expected`, as a JPEG at quality 82 keeps a flat colour.
fn near(pixel: Rgb<u8>, expected: [u8; 3]) -> bool {
    pixel
        .0
        .iter()
        .zip(expected)
        .all(|(&channel, expected)| channel.abs_diff(expected) <= 24)
}

/// The marker of the segment EXIF is written in.
const APP1: u8 = 0xE1;
/// The marker of the segment the image data begins with.
const START_OF_SCAN: u8 = 0xDA;

/// The JPEG segments before the image data begins, by their marker.
fn segment_markers(jpeg: &[u8]) -> Vec<u8> {
    assert_eq!(
        &jpeg[..2],
        [0xFF, 0xD8],
        "a JPEG starts with its start of image"
    );
    let mut markers = Vec::new();
    let mut at = 2;
    while at + 4 <= jpeg.len() && jpeg[at] == 0xFF {
        let marker = jpeg[at + 1];
        markers.push(marker);
        if marker == START_OF_SCAN {
            break;
        }
        let length = usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
        at += 2 + length;
    }
    markers
}

/// Asserts the cleaner refuses `file` for `refusal`, both as an Image and as an Avatar.
async fn assert_refused(file: Vec<u8>, refusal: CleaningRefusal, name: &str) {
    let cleaner = JpegCleaner::new();

    assert_eq!(
        cleaner.clean_image(file.clone()).await,
        Err(refusal),
        "{name} as an Image"
    );
    assert_eq!(
        cleaner.clean_avatar(file).await,
        Err(refusal),
        "{name} as an Avatar"
    );
}

#[tokio::test]
async fn a_jpeg_comes_out_as_two_jpegs_of_at_most_1600_and_400_px() {
    let cleaned = JpegCleaner::new()
        .clean_image(picture("sideways-with-gps.jpg"))
        .await
        .unwrap();

    assert_eq!((cleaned.large.width, cleaned.large.height), (800, 1600));
    assert_eq!((cleaned.small.width, cleaned.small.height), (200, 400));
    decoded(&cleaned.large);
    decoded(&cleaned.small);
}

#[tokio::test]
async fn a_png_comes_out_as_two_jpegs_of_at_most_1600_and_400_px() {
    let cleaned = JpegCleaner::new()
        .clean_image(picture("transparent.png"))
        .await
        .unwrap();

    assert_eq!((cleaned.large.width, cleaned.large.height), (1600, 533));
    assert_eq!((cleaned.small.width, cleaned.small.height), (400, 133));
    decoded(&cleaned.large);
    decoded(&cleaned.small);
}

#[tokio::test]
async fn a_webp_comes_out_as_two_jpegs_of_at_most_1600_and_400_px() {
    let cleaned = JpegCleaner::new()
        .clean_image(picture("transparent.webp"))
        .await
        .unwrap();

    assert_eq!((cleaned.large.width, cleaned.large.height), (1600, 533));
    assert_eq!((cleaned.small.width, cleaned.small.height), (400, 133));
    decoded(&cleaned.large);
    decoded(&cleaned.small);
}

#[tokio::test]
async fn a_webp_smaller_than_400_px_comes_out_at_its_own_size_in_both_versions() {
    let cleaned = JpegCleaner::new()
        .clean_image(picture("small.webp"))
        .await
        .unwrap();

    for version in [&cleaned.large, &cleaned.small] {
        assert_eq!((version.width, version.height), (300, 200));
        assert!(near(*decoded(version).get_pixel(150, 100), [240, 200, 40]));
    }
}

#[tokio::test]
async fn the_gps_tagged_photo_comes_out_with_no_exif_and_upright() {
    let sent = picture("sideways-with-gps.jpg");
    assert!(
        segment_markers(&sent).contains(&APP1),
        "the photo sent carries EXIF, or this test proves nothing"
    );

    let cleaned = JpegCleaner::new().clean_image(sent).await.unwrap();

    for version in [&cleaned.large, &cleaned.small] {
        let markers = segment_markers(&version.bytes);
        assert_eq!(markers.last(), Some(&START_OF_SCAN));
        assert!(!markers.contains(&APP1), "no EXIF segment: {markers:x?}");
        // Stored red on the left and blue on the right, a quarter turn clockwise shows red on
        // top and blue below, in a picture taller than it is wide.
        let upright = decoded(version);
        let (width, height) = upright.dimensions();
        assert!(height > width);
        assert!(near(
            *upright.get_pixel(width / 2, height / 8),
            [220, 30, 30]
        ));
        assert!(near(
            *upright.get_pixel(width / 2, height * 7 / 8),
            [30, 30, 220]
        ));
    }
}

#[tokio::test]
async fn a_transparent_png_or_webp_comes_out_on_white() {
    for name in ["transparent.png", "transparent.webp"] {
        let cleaned = JpegCleaner::new().clean_image(picture(name)).await.unwrap();

        let large = decoded(&cleaned.large);
        // The left third is transparent over black pixels, then green, then blue.
        assert!(near(*large.get_pixel(200, 266), [255, 255, 255]), "{name}");
        assert!(near(*large.get_pixel(800, 266), [30, 200, 30]), "{name}");
        assert!(near(*large.get_pixel(1400, 266), [30, 30, 220]), "{name}");
    }
}

#[tokio::test]
async fn an_avatar_comes_out_as_one_256_px_square_taken_from_the_centre() {
    let avatar = JpegCleaner::new()
        .clean_avatar(picture("transparent.png"))
        .await
        .unwrap();

    assert_eq!((avatar.width, avatar.height), (AVATAR_SIDE, AVATAR_SIDE));
    // The centre of a picture three times as wide as it is tall is its green middle third.
    let square = decoded(&avatar);
    for (x, y) in [(4, 4), (251, 4), (128, 128), (4, 251), (251, 251)] {
        assert!(near(*square.get_pixel(x, y), [30, 200, 30]), "({x}, {y})");
    }
}

#[tokio::test]
async fn a_gif_an_svg_and_a_text_file_named_jpg_are_unreadable() {
    for name in ["picture.gif", "picture.svg", "not-a-picture.jpg"] {
        assert_refused(picture(name), CleaningRefusal::Unreadable, name).await;
    }
}

#[tokio::test]
async fn a_file_over_8_mb_is_too_heavy() {
    // A real PNG followed by bytes, so that only its weight is wrong.
    let mut heavy = picture("transparent.png");
    heavy.resize(FILE_BYTES_MAX + 1, 0);

    assert_refused(heavy, CleaningRefusal::TooHeavy, "a file over 8 MB").await;
}

#[tokio::test]
async fn a_file_of_exactly_8_mb_is_not_too_heavy() {
    let mut heaviest = picture("transparent.png");
    heaviest.resize(FILE_BYTES_MAX, 0);

    assert!(JpegCleaner::new().clean_image(heaviest).await.is_ok());
}

#[tokio::test]
async fn a_png_whose_header_claims_over_50_megapixels_is_refused_without_decoding_its_pixels() {
    // Its data is a few bytes, so decoding it would answer that it is unreadable: only its
    // header can make it too heavy.
    let name = "over-50-megapixels.png";

    assert_refused(picture(name), CleaningRefusal::TooHeavy, name).await;
}

#[tokio::test]
async fn a_png_under_50_megapixels_too_deep_to_decode_within_the_limit_is_refused_without_decoding()
{
    // 48 megapixels of 16 bits a channel with transparency take 384 MB decoded; its data is a
    // few bytes, as above.
    let name = "deep-48-megapixels.png";

    assert_refused(picture(name), CleaningRefusal::TooHeavy, name).await;
}
