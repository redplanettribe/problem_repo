/// The version of the **Privacy notice** a person consents to today (ADR 0014).
///
/// A material change to the notice (a new purpose, kind of data or recipient) bumps it in the
/// same pull request, and every **Member** whose consent is to an older version is asked again.
/// A typo fix does not. CONTRIBUTING.md, "Changing the Privacy notice", lists what a bump
/// changes with it.
pub const CONSENT_VERSION: u32 = 1;
