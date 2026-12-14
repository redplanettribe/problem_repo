use domain::images::ImageKey;

/// The operating system could not supply random bytes, so no key was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the system could not supply random bytes")]
pub struct NoRandomness;

/// A key for a new **Image**: 128 random bits from the operating system (spec #281), so that
/// nobody can guess the address of a picture they were not shown.
///
/// # Errors
///
/// [`NoRandomness`] when the operating system supplies none; the cause is logged.
pub fn new_image_key() -> Result<ImageKey, NoRandomness> {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits).map_err(|error| {
        tracing::error!(%error, "the system could not supply random bytes");
        NoRandomness
    })?;
    Ok(ImageKey::from_bits(u128::from_le_bytes(bits)))
}
