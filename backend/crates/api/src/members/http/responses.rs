use domain::members::{LoginAttempt, Member};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::members::CONSENT_VERSION;

/// The Member who is logged in, as only they may see themselves.
// Named `CurrentMember` in the API contract; the suffix keeps it apart from the extractor here.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = CurrentMember)]
pub struct CurrentMemberResponse {
    /// The Username, exactly as the Member typed it.
    pub username: String,
    /// The Username's folded form, which the address of the Member's **Public page** spells:
    /// lowercased, accents removed, ñ read as n (ADR 0013, ADR 0021).
    pub username_folded: String,
    /// The email address the Member logs in with. Private to the Member.
    pub email: String,
    /// When the Member last accepted the Privacy notice. RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub consented_at: OffsetDateTime,
    /// Whether that consent is to the Privacy notice in force today. When it is not, the
    /// Member is asked to accept the current one.
    pub consent_is_current: bool,
}

impl CurrentMemberResponse {
    /// `member` with the address of their email **Login**, which the entity does not hold.
    pub fn new(member: &Member, email: String) -> Self {
        Self {
            username: member.username().as_typed().to_owned(),
            username_folded: member.username().folded().to_owned(),
            email,
            consented_at: member.consented_at(),
            consent_is_current: member.consent_is_current(CONSENT_VERSION),
        }
    }
}

/// Whether a login attempt is a Pending login: its Login code was verified for an address
/// that is no Member's Login, and the person has yet to pick a Username and consent.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PendingLogin)]
pub enum PendingLoginResponse {
    /// The code was not verified: the person has yet to type it.
    None,
    /// The Pending login is held, so the person can become a Member.
    Live,
    /// The Pending login was held for its hour, and the person must ask for a new code.
    Expired,
}

impl PendingLoginResponse {
    fn new(attempt: &LoginAttempt, now: OffsetDateTime) -> Self {
        if attempt.is_pending_login(now) {
            Self::Live
        } else if attempt.pending_login_has_expired(now) {
            Self::Expired
        } else {
            Self::None
        }
    }
}

/// The login attempt of the browser that asks: what its page shows while the person looks for
/// the Login code, and whether they have gone on to pick a Username.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = LoginAttempt)]
pub struct LoginAttemptResponse {
    /// The email address the Login code was sent to, trimmed and lowercased.
    pub email: String,
    /// How many more times a Login code may be typed before the one that was sent is void.
    pub tries_left: u32,
    /// Whether the Login code that was sent can still be typed: it has tries left and its
    /// 10 minutes have not passed. When it cannot, only a new code helps.
    pub code_can_be_tried: bool,
    /// Whether the attempt is a Pending login, and whether it is still held.
    pub pending_login: PendingLoginResponse,
}

impl LoginAttemptResponse {
    /// `attempt` as its browser sees it at `now`.
    pub fn new(attempt: &LoginAttempt, now: OffsetDateTime) -> Self {
        Self {
            email: attempt.address().as_str().to_owned(),
            tries_left: attempt.tries_left(),
            code_can_be_tried: attempt.code_can_be_tried(now),
            pending_login: PendingLoginResponse::new(attempt, now),
        }
    }
}
