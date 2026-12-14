//! The operating system's random source, which several features draw secrets and keys from.

/// The operating system could not supply random bytes, so nothing was issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the system could not supply random bytes")]
pub struct NoRandomness;

/// Fills `bytes` from the operating system's random source.
///
/// # Errors
///
/// [`NoRandomness`] when that source fails; why is logged here.
pub fn fill_random(bytes: &mut [u8]) -> Result<(), NoRandomness> {
    getrandom::fill(bytes).map_err(|error| {
        tracing::error!(%error, "the system could not supply random bytes");
        NoRandomness
    })
}
