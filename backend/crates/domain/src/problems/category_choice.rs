/// The slug of "Otro", the **Category** a post that fits no other is filed under. A slug
/// never changes, so this one names it whatever its name becomes.
pub const OTHER_CATEGORY: &str = "otro";

/// The most **Categories** a post is filed under, a **Problem** or a **Solution** (ADR 0026,
/// ADR 0027).
pub const MAX_CATEGORIES: usize = 3;

/// A rule of the choice of **Categories** that was broken.
///
/// Each is its own variant so the form can say exactly what to untick; the Spanish copy for
/// each lives in the frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CategoryError {
    /// No **Category** the list holds was chosen.
    #[error("a post is filed under at least one Category")]
    NoneChosen,
    /// More than three **Categories** were chosen.
    #[error("a post is filed under at most three Categories")]
    TooMany,
    /// "Otro" was chosen with another **Category**.
    #[error("a post filed under Otro is filed under no other Category")]
    OtherWithAnother,
}

/// The **Categories** a post is filed under, by slug: one to three, or "Otro" alone, in
/// the list's order, which is the order a post's read gives them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryChoice(Vec<String>);

impl CategoryChoice {
    /// The **Categories** of `chosen` that `known`, the list maintainers define, holds.
    ///
    /// `known` is in the list's order. A slug the list does not hold is treated as nothing
    /// chosen, as a box the form never showed would be, and a slug chosen twice counts once.
    ///
    /// # Errors
    ///
    /// The [`CategoryError`] of the first rule broken, in this order: none chosen, more than
    /// three, "Otro" with another.
    pub fn new<C, K>(chosen: &[C], known: &[K]) -> Result<Self, CategoryError>
    where
        C: AsRef<str>,
        K: AsRef<str>,
    {
        let slugs: Vec<String> = known
            .iter()
            .map(AsRef::as_ref)
            .filter(|slug| chosen.iter().any(|chosen| chosen.as_ref() == *slug))
            .map(str::to_owned)
            .collect();
        if slugs.is_empty() {
            return Err(CategoryError::NoneChosen);
        }
        if slugs.len() > MAX_CATEGORIES {
            return Err(CategoryError::TooMany);
        }
        if slugs.len() > 1 && slugs.iter().any(|slug| slug == OTHER_CATEGORY) {
            return Err(CategoryError::OtherWithAnother);
        }
        Ok(Self(slugs))
    }

    /// The slugs of the **Categories** chosen, in the list's order.
    #[must_use]
    pub fn slugs(&self) -> &[String] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The twelve **Categories** the site opens with (spec #311), by slug.
    const KNOWN: [&str; 12] = [
        "movilidad",
        "seguridad",
        "basura",
        "servicios-basicos",
        "espacio-publico",
        "salud",
        "educacion",
        "medio-ambiente",
        "tramites",
        "economia",
        "comunidad",
        "otro",
    ];

    fn chosen(slugs: &[&str]) -> Result<Vec<String>, CategoryError> {
        CategoryChoice::new(slugs, &KNOWN).map(|choice| choice.slugs().to_vec())
    }

    fn owned(slugs: &[&str]) -> Vec<String> {
        slugs.iter().map(|slug| (*slug).to_owned()).collect()
    }

    #[test]
    fn none_chosen_is_refused_as_none() {
        assert_eq!(chosen(&[]), Err(CategoryError::NoneChosen));
    }

    #[test]
    fn one_category_passes() {
        assert_eq!(chosen(&["movilidad"]), Ok(owned(&["movilidad"])));
    }

    #[test]
    fn three_categories_pass_in_the_lists_order() {
        assert_eq!(
            chosen(&["salud", "movilidad", "basura"]),
            Ok(owned(&["movilidad", "basura", "salud"]))
        );
    }

    #[test]
    fn four_categories_are_refused_as_too_many() {
        assert_eq!(
            chosen(&["movilidad", "seguridad", "basura", "salud"]),
            Err(CategoryError::TooMany)
        );
    }

    #[test]
    fn otro_alone_passes() {
        assert_eq!(chosen(&["otro"]), Ok(owned(&["otro"])));
    }

    #[test]
    fn otro_with_another_is_refused_as_otro_with_another() {
        assert_eq!(
            chosen(&["movilidad", "otro"]),
            Err(CategoryError::OtherWithAnother)
        );
        assert_eq!(
            chosen(&["otro", "salud", "basura"]),
            Err(CategoryError::OtherWithAnother)
        );
    }

    #[test]
    fn an_unknown_slug_counts_as_not_chosen() {
        assert_eq!(chosen(&["parques"]), Err(CategoryError::NoneChosen));
        assert_eq!(chosen(&["parques", "salud"]), Ok(owned(&["salud"])));
        assert_eq!(
            chosen(&["movilidad", "seguridad", "basura", "Salud"]),
            Ok(owned(&["movilidad", "seguridad", "basura"]))
        );
        assert_eq!(chosen(&["otro", "Movilidad"]), Ok(owned(&["otro"])));
    }

    #[test]
    fn a_category_chosen_twice_counts_once() {
        assert_eq!(chosen(&["salud", "salud"]), Ok(owned(&["salud"])));
        assert_eq!(chosen(&["otro", "otro"]), Ok(owned(&["otro"])));
    }

    #[test]
    fn each_error_says_which_rule_was_broken() {
        let messages = [
            (
                CategoryError::NoneChosen,
                "a post is filed under at least one Category",
            ),
            (
                CategoryError::TooMany,
                "a post is filed under at most three Categories",
            ),
            (
                CategoryError::OtherWithAnother,
                "a post filed under Otro is filed under no other Category",
            ),
        ];
        for (error, message) in messages {
            assert_eq!(error.to_string(), message);
        }
    }
}
