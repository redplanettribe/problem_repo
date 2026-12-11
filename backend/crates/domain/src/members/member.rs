use time::OffsetDateTime;
use uuid::Uuid;

use super::Username;

/// The internal identity of a **Member**.
///
/// Attribution and **Logins** point at this id, never at the **Username**, which is only a
/// label on it (ADR 0013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemberId(Uuid);

impl MemberId {
    /// The id wrapping `uuid`; the caller issues it, so the value object stays pure.
    #[must_use]
    pub const fn new(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// The id as the UUID adapters store.
    #[must_use]
    pub const fn as_uuid(&self) -> Uuid {
        self.0
    }
}

impl std::fmt::Display for MemberId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A person in the community who has logged in, picked a **Username** and consented to the
/// **Privacy notice** (GLOSSARY.md, ADR 0014).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    id: MemberId,
    username: Username,
    consented_at: OffsetDateTime,
    consent_version: u32,
}

impl Member {
    /// A new **Member**, who consented at `now` to the **Privacy notice** at `consent_version`.
    ///
    /// There is no **Member** before this moment: the use case builds one only once the person
    /// has picked an available **Username** and ticked both boxes (ADR 0014). The caller
    /// supplies the id and the clock reading, so the entity stays pure.
    #[must_use]
    pub const fn new(
        id: MemberId,
        username: Username,
        consent_version: u32,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            username,
            consented_at: now,
            consent_version,
        }
    }

    /// Rebuilds a **Member** an adapter read from storage; nothing is validated.
    #[must_use]
    pub const fn from_storage(
        id: MemberId,
        username: Username,
        consent_version: u32,
        consented_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            username,
            consented_at,
            consent_version,
        }
    }

    /// The internal identity of the **Member**, which never changes.
    #[must_use]
    pub const fn id(&self) -> MemberId {
        self.id
    }

    /// The name the **Member** is known by publicly.
    #[must_use]
    pub const fn username(&self) -> &Username {
        &self.username
    }

    /// When the **Member** last accepted the **Privacy notice**.
    #[must_use]
    pub const fn consented_at(&self) -> OffsetDateTime {
        self.consented_at
    }

    /// The version of the **Privacy notice** the **Member** consented to.
    #[must_use]
    pub const fn consent_version(&self) -> u32 {
        self.consent_version
    }

    /// Whether the **Member**'s consent is to the **Privacy notice** at `current_version`,
    /// the one in force. When it is not, they are asked again (ADR 0014).
    #[must_use]
    pub const fn consent_is_current(&self, current_version: u32) -> bool {
        self.consent_version == current_version
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::Duration;

    use super::*;

    const UUID: Uuid = Uuid::from_u128(0x0193_a5c0_0000_7000_8000_0000_0000_0001);
    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    #[test]
    fn a_member_id_keeps_the_uuid_it_was_given() {
        assert_eq!(MemberId::new(UUID).as_uuid(), UUID);
    }

    #[test]
    fn a_member_id_is_displayed_as_its_uuid() {
        assert_eq!(
            MemberId::new(UUID).to_string(),
            "0193a5c0-0000-7000-8000-000000000001"
        );
    }

    #[test]
    fn a_new_member_keeps_the_id_and_the_username_as_typed() {
        let member = Member::new(MemberId::new(UUID), Username::new("José").unwrap(), 1, NOW);

        assert_eq!(member.id(), MemberId::new(UUID));
        assert_eq!(member.username().as_typed(), "José");
        assert_eq!(member.username().folded(), "jose");
    }

    #[test]
    fn a_new_member_consented_at_the_moment_they_became_a_member_to_the_version_given() {
        let member = Member::new(
            MemberId::new(UUID),
            Username::new("vecina").unwrap(),
            3,
            NOW,
        );

        assert_eq!(member.consented_at(), NOW);
        assert_eq!(member.consent_version(), 3);
    }

    #[test]
    fn consent_is_current_only_when_it_is_to_the_version_in_force() {
        let member = Member::new(MemberId::new(UUID), Username::new("ana").unwrap(), 2, NOW);

        assert!(member.consent_is_current(2));
        assert!(!member.consent_is_current(3));
    }

    #[test]
    fn a_member_rebuilt_from_storage_keeps_every_stored_field() {
        let consented_at = NOW + Duration::days(3);

        let member = Member::from_storage(
            MemberId::new(UUID),
            Username::from_storage("Peña".to_owned()),
            2,
            consented_at,
        );

        assert_eq!(member.id(), MemberId::new(UUID));
        assert_eq!(member.username().as_typed(), "Peña");
        assert_eq!(member.consented_at(), consented_at);
        assert_eq!(member.consent_version(), 2);
    }
}
