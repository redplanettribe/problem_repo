//! The `openapi` binary: writes the API contract to `backend/openapi.json`, which is committed.
//! `just gen` runs it; a test in the `api` crate fails when the committed file is stale.

use anyhow::Context;

/// `backend/openapi.json`, resolved from this crate so it works from any directory.
const OUTPUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi.json");

fn main() -> anyhow::Result<()> {
    let json = api::openapi_json().context("cannot serialise the OpenAPI document")?;
    std::fs::write(OUTPUT, json).with_context(|| format!("cannot write {OUTPUT}"))?;
    Ok(())
}
