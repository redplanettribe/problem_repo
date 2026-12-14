use domain::images::ImageKey;

use crate::randomness::{NoRandomness, fill_random};

/// A key for a new **Image**: 128 random bits from the operating system (spec #281), so that
/// nobody can guess the address of a picture they were not shown.
///
/// # Errors
///
/// [`NoRandomness`] when the operating system supplies none; the cause is logged.
pub fn new_image_key() -> Result<ImageKey, NoRandomness> {
    let mut bits = [0; 16];
    fill_random(&mut bits)?;
    Ok(ImageKey::from_bits(u128::from_le_bytes(bits)))
}
