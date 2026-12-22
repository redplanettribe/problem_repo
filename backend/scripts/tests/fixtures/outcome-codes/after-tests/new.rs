#[cfg(test)]
use std::fmt::Write;

const FIRST: &str = "/publicar?error=primero";

impl Page {
    #[cfg(test)]
    fn address() -> &'static str {
        "/publicar?error=prueba"
    }

    const SECOND: &str = "/publicar?error=segundo";
}

#[cfg(test)]
mod tests {
    const EXPECTED: &str = "/publicar?error=prueba";
}

const THIRD: &str = "/publicar?error=tercero";

#[cfg(test)]
const A_LONG_ADDRESS_THAT_THE_TESTS_COMPARE_WITH_THE_ONE_ANSWERED: &str =
    "/publicar?error=prueba";

const FOURTH: &str = "/publicar?error=cuarto";

#[cfg(test)]
#[expect(
    clippy::too_many_arguments,
    reason = "a test names each"
)]
fn long_signature(
    page: &str,
) -> String {
    let first = page.len();
    format!("{page}?error=prueba{first}")
}

const FIFTH: &str = "/publicar?error=quinto";
