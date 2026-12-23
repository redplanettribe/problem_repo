//! Where the browser is sent after a **Member** sent the form on `/perfil` that sets their
//! **Avatar**, or pressed "Quitar la foto" (spec #281, "The API").
//!
//! Both are plain HTML forms, so every answer is a `303`. A refusal names why with a code of
//! [`ProfilePageError`] in the query string, and `/perfil` picks the Spanish copy for it, in the
//! row of the **Avatar**. Nothing the **Member** sent travels in a URL.

use axum::response::Response;
use domain::images::application::CleaningRefusal;
use domain::problems::CapReached;

use super::outcome_codes::{AvatarSettingCode, ProfilePageError, ProfilePageNotice};
use crate::http::redirect::{see_other, see_other_with_code, with_code};
use crate::http::wait::wait_in_query;

/// The page of the **Member's** own data, where the **Avatar** is set and removed.
const PROFILE_PAGE: &str = "/perfil";

/// `/perfil`, which says the **Avatar** was saved.
pub fn saved() -> Response {
    see_other_with_code(PROFILE_PAGE, ProfilePageNotice::AvatarSaved)
}

/// `/perfil`, with the **Avatar** removed or none to remove.
pub fn removed() -> Response {
    see_other(PROFILE_PAGE.to_owned())
}

/// `/perfil`, which says the **Member** is **Blocked**.
pub fn blocked() -> Response {
    setting_closed(AvatarSettingCode::Blocked)
}

/// `/perfil`, naming why the file was not kept.
pub fn refused(refusal: CleaningRefusal) -> Response {
    see_other_with_code(PROFILE_PAGE, ProfilePageError::Picture(refusal.into()))
}

/// `/perfil`, naming the cap that refused the change; the **Member's** carries the wait until one
/// more fits, `minutos=<n>` under an hour and `horas=<n>` otherwise, rounded up.
pub fn cap_reached(reached: CapReached) -> Response {
    let CapReached::SiteWide(_) = reached else {
        // AVATAR_CHANGE_CAPS allows 3 a day, the first day too, and none by the minute, so
        // every cap of the Member's is the daily one.
        let error = ProfilePageError::AvatarSetting(AvatarSettingCode::DailyCap);
        let page = with_code(PROFILE_PAGE, error);
        return see_other(format!("{page}&{}", wait_in_query(reached.wait())));
    };
    setting_closed(AvatarSettingCode::SiteCap)
}

fn setting_closed(code: AvatarSettingCode) -> Response {
    see_other_with_code(PROFILE_PAGE, ProfilePageError::AvatarSetting(code))
}
