use domain::members::{AvatarKey, LoginAttempt, Member};
use domain::problems::CapReached;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::http::wait::WaitResponse;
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
    /// The key of the Member's **Avatar**, which `/api/v1/avatars/<key>.jpg` serves: 32
    /// lowercase hexadecimal digits; null when they have none.
    #[schema(required = true)]
    pub avatar_key: Option<String>,
    /// Whether the Member may set an **Avatar** now, so `/perfil` hides the file control when
    /// they may not. Removing one is always open.
    pub avatar_setting: AvatarSettingResponse,
    /// How many **Solutions** they posted are on the site, from 0, their **Hidden** ones
    /// counted: what their own **Public page** counts to them.
    #[schema(minimum = 0)]
    pub solution_count: i64,
    /// How many **Comments** they wrote are on the site, **Replies** included, from 0, their
    /// **Hidden** ones and those under a **Hidden** **Post** counted: what their own list holds.
    #[schema(minimum = 0)]
    pub comment_count: i64,
}

impl CurrentMemberResponse {
    /// `member` with what the entity does not hold: the address of their email **Login**, their
    /// **Avatar**, whether they may set one now, how many **Solutions** they posted and how many
    /// **Comments** they wrote.
    pub fn new(
        member: &Member,
        email: String,
        avatar: Option<&AvatarKey>,
        avatar_setting: AvatarSettingResponse,
        solution_count: i64,
        comment_count: i64,
    ) -> Self {
        Self {
            username: member.username().as_typed().to_owned(),
            username_folded: member.username().folded().to_owned(),
            email,
            consented_at: member.consented_at(),
            consent_is_current: member.consent_is_current(CONSENT_VERSION),
            avatar_key: avatar.map(|key| key.as_str().to_owned()),
            avatar_setting,
            solution_count,
            comment_count,
        }
    }
}

/// Whether the Member may set an **Avatar** now. Both fields are null when they may.
// Named `AvatarSetting` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AvatarSetting)]
pub struct AvatarSettingResponse {
    /// Why setting one would be refused now, or null when it would not.
    #[schema(required = true)]
    pub refusal: Option<AvatarSettingRefusalResponse>,
    /// How long until one more change fits, for the Member's own cap; null otherwise, the
    /// site's cap included, which closes uploading for an unknown while.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl AvatarSettingResponse {
    /// For a **Blocked** Member, whom the change refuses before it reads the file or the caps.
    pub const fn blocked() -> Self {
        Self {
            refusal: Some(AvatarSettingRefusalResponse::Blocked),
            wait: None,
        }
    }

    /// For a Member who may write, whom the upload `cap` refuses one more change, if one does.
    pub fn capped(cap: Option<CapReached>) -> Self {
        let (refusal, wait) = match cap {
            None => (None, None),
            // `/perfil` says to try later, as the route's answer carries no wait either.
            Some(CapReached::SiteWide(_)) => (Some(AvatarSettingRefusalResponse::SiteWide), None),
            // Every cap of the Member's is the daily one (AVATAR_CHANGE_CAPS).
            Some(reached) => (
                Some(AvatarSettingRefusalResponse::PerDay),
                Some(WaitResponse::from(reached.wait())),
            ),
        };
        Self { refusal, wait }
    }
}

/// Why setting an **Avatar** would be refused now. A block comes before the caps, and the
/// whole site's cap before the Member's.
// Named `AvatarSettingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AvatarSettingRefusal)]
pub enum AvatarSettingRefusalResponse {
    /// The Member is Blocked: they may remove their Avatar, not set one.
    Blocked,
    /// The whole site took 100 uploads in the last hour or 300 in the last day, Images and
    /// Avatars together: uploading is closed for everyone.
    SiteWide,
    /// The Member changed their Avatar 3 times in the last day.
    PerDay,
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
