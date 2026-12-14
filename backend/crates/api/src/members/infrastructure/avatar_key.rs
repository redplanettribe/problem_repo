use domain::members::AvatarKey;

use crate::randomness::{NoRandomness, fill_random};

/// A key for a new **Avatar**: 128 random bits from the operating system (spec #281), so that
/// nobody can guess the address of one they were not shown, and an old address never names
/// the new picture.
///
/// # Errors
///
/// [`NoRandomness`] when the operating system supplies none; the cause is logged.
pub fn new_avatar_key() -> Result<AvatarKey, NoRandomness> {
    let mut bits = [0; 16];
    fill_random(&mut bits)?;
    Ok(AvatarKey::from_bits(u128::from_le_bytes(bits)))
}
