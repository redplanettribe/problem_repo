//! The limits on a file a **Member** sends and on what is kept of it (spec #281, "What is
//! accepted" and "Cleaning"). The cleaner applies them; the `domain` crate holds them so that no
//! adapter decides them.

use time::Duration;

use crate::problems::PostingCaps;

/// The most a file may weigh: 8 MB, in the decimal megabytes a phone shows a file's size in, so
/// that a file the phone calls "8 MB" or less is never refused for its weight. It sits well
/// below the 10 MiB above which Next.js cuts a body.
pub const FILE_BYTES_MAX: usize = 8_000_000;

/// The most pixels a picture may have: 50 megapixels, read from its header before any pixel is
/// decoded, since a small file can claim a picture far too large to decode.
pub const PIXELS_MAX: u64 = 50_000_000;

/// The longest side of the version of an **Image** its **Problem's** page shows.
pub const IMAGE_LARGE_SIDE: u32 = 1600;

/// The longest side of the small version of an **Image**, kept so that lists can show it later.
pub const IMAGE_SMALL_SIDE: u32 = 400;

/// The side of the square an **Avatar** is kept as.
pub const AVATAR_SIDE: u32 = 256;

/// The most **Images** a post of either kind holds at once; a fourth waits until one is deleted.
pub const IMAGES_PER_POST_MAX: usize = 3;

/// The caps on adding **Images** (spec #281, "Caps"; ADR 0019): a **Member** adds 10 a day,
/// or 3 on their first day; the whole site takes 100 uploads an hour and 300 a day, **Images**
/// and **Avatars** together, each counted from the log of uploads, so a deleted **Image**
/// still counts and a refused file never does.
pub const IMAGE_UPLOAD_CAPS: PostingCaps = PostingCaps::daily(3, 10, 100, 300);

/// The caps on changing an **Avatar** (spec #281, "Caps"): a **Member** sets 3 a day, on their
/// first day too; the whole site's caps are those of [`IMAGE_UPLOAD_CAPS`], which count every
/// upload of a picture, so an **Avatar** counts toward them and can fill them. A **Member's**
/// **Avatars** and **Images** count apart, so changing one never uses up the other.
pub const AVATAR_CHANGE_CAPS: PostingCaps = PostingCaps::daily(3, 3, 100, 300);

/// How old an object no row points at must be before the hourly cleanup deletes it (spec #281,
/// "The cleanup and the commands"): an upload writes its objects before its row, and the hour
/// keeps the cleanup off an upload caught between the two.
pub const UNHELD_OBJECT_KEPT_FOR: Duration = Duration::hours(1);

/// How long the log of uploads keeps a row: a day, the longest window a cap on uploads looks
/// back, so the hourly cleanup deletes only rows no cap counts any more.
pub const UPLOADS_KEPT_FOR: Duration = Duration::days(1);

/// The most characters the description of an **Image** may have, once read as one line: what a
/// screen reader reads in its place.
pub const DESCRIPTION_CHARS_MAX: usize = 200;

/// The width and height a picture of `width` by `height` is kept at when its longest side may
/// be at most `longest_side`: scaled down to it with its proportions, never enlarged.
///
/// The shorter side is rounded to the nearest pixel and never falls below one, so a picture as
/// thin as a line still has one.
#[must_use]
pub fn fit_within(width: u32, height: u32, longest_side: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= longest_side {
        return (width, height);
    }
    let scaled = |side: u32| {
        let scaled = (u64::from(side) * u64::from(longest_side) + u64::from(longest) / 2)
            / u64::from(longest);
        u32::try_from(scaled).map_or(longest_side, |scaled| scaled.max(1))
    };
    (scaled(width), scaled(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_takes_100_uploads_an_hour_and_300_a_day() {
        let site: Vec<_> = IMAGE_UPLOAD_CAPS
            .site_wide()
            .iter()
            .flatten()
            .map(|cap| (cap.limit(), cap.window()))
            .collect();

        assert_eq!(
            site,
            [
                (100, time::Duration::hours(1)),
                (300, time::Duration::days(1))
            ]
        );
    }

    #[test]
    fn avatars_share_the_sites_caps_with_images() {
        assert_eq!(
            AVATAR_CHANGE_CAPS.site_wide(),
            IMAGE_UPLOAD_CAPS.site_wide()
        );
    }

    #[test]
    fn the_log_of_uploads_keeps_every_row_a_cap_counts() {
        let now = time::OffsetDateTime::UNIX_EPOCH;
        let first_day = now - time::Duration::hours(1);
        for caps in [IMAGE_UPLOAD_CAPS, AVATAR_CHANGE_CAPS] {
            for consented_at in [first_day, now - time::Duration::days(30)] {
                let counted_after = caps.in_force(consented_at, now).counted_after();
                assert!(now - counted_after <= UPLOADS_KEPT_FOR);
            }
        }
    }

    #[test]
    fn a_picture_larger_than_the_side_is_scaled_down_with_its_proportions() {
        assert_eq!(fit_within(4000, 3000, IMAGE_LARGE_SIDE), (1600, 1200));
        assert_eq!(fit_within(1000, 2000, IMAGE_SMALL_SIDE), (200, 400));
    }

    #[test]
    fn a_picture_within_the_side_is_kept_at_its_own_size() {
        assert_eq!(fit_within(300, 200, IMAGE_SMALL_SIDE), (300, 200));
        assert_eq!(fit_within(400, 400, IMAGE_SMALL_SIDE), (400, 400));
    }

    #[test]
    fn the_shorter_side_is_rounded_to_the_nearest_pixel() {
        assert_eq!(fit_within(2400, 800, IMAGE_LARGE_SIDE), (1600, 533));
        assert_eq!(fit_within(2400, 801, IMAGE_LARGE_SIDE), (1600, 534));
    }

    #[test]
    fn a_picture_as_thin_as_a_line_keeps_one_pixel() {
        assert_eq!(fit_within(10_000, 1, IMAGE_SMALL_SIDE), (400, 1));
    }
}
