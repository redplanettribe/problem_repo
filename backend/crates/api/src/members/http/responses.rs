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
            email,
            consented_at: member.consented_at(),
            consent_is_current: member.consent_is_current(CONSENT_VERSION),
        }
    }
}

/// The login attempt of the browser that asks: what its page shows while the person looks for
/// the Login code.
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
}

impl LoginAttemptResponse {
    /// `attempt` as its browser sees it at `now`.
    pub fn new(attempt: &LoginAttempt, now: OffsetDateTime) -> Self {
        Self {
            email: attempt.address().as_str().to_owned(),
            tries_left: attempt.tries_left(),
            code_can_be_tried: attempt.code_can_be_tried(now),
        }
    }
}
