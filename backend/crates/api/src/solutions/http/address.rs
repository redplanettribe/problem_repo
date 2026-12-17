//! A **Solution's** address on the site (ADR 0018), in the shape of a **Problem's**.

use domain::text::slug;

/// The path of the page of the **Solution** numbered `number` and named `name`:
/// `/soluciones/<number>-<slug>`, or `/soluciones/<number>` when the name leaves no slug.
pub fn solution_path(number: i64, name: &str) -> String {
    let slug = slug(name);
    if slug.is_empty() {
        solution_number_path(number)
    } else {
        format!("/soluciones/{number}-{slug}")
    }
}

/// The path of the page of the **Solution** numbered `number`, whatever its slug: the page
/// redirects it to its current address, or renders the `404` page when no **Solution** the
/// reader sees has the number.
pub fn solution_number_path(number: i64) -> String {
    format!("/soluciones/{number}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solutions_path_carries_its_number_and_the_slug_of_its_name() {
        assert_eq!(
            solution_path(12, "Mapa de la basura"),
            "/soluciones/12-mapa-de-la-basura"
        );
    }

    #[test]
    fn a_name_that_leaves_no_slug_gives_the_bare_number() {
        assert_eq!(solution_path(7, "¿?"), "/soluciones/7");
    }
}
