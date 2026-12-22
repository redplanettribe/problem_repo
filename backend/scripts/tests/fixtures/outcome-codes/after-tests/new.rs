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
