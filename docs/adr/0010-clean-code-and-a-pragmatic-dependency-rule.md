# Clean Code in full, Clean Architecture's Dependency Rule pragmatically

The code follows Clean Code in full and Clean Architecture's Dependency Rule pragmatically: source dependencies point inward, and the domain knows nothing of HTTP, SQL or JSON, but there is no ceremony where it protects nothing.
The backend is sliced by feature, with layers inside each feature: `domain` and `application` live in the `domain` crate, `infrastructure` and `http` in the `api` crate, so the compiler checks the direction between the crates and `cargo deny` bans the framework crates from `domain`.
A write always goes through a use case; a read may go from the handler straight to a read query, with no use case or entity, because listing protects no invariant.
The frontend, still render-only (ADR 0001), keeps every API call in a named function of a per-feature API module, and ESLint checks its import boundaries.
[`ARCHITECTURE.md`](../../ARCHITECTURE.md) is the working description of all of this; this record says why.
Before it, the only feature's single struct was at once the domain type, the database row and the API response, and every new feature would have copied that shape or invented its own.

## Considered Options

- **Strict Clean Architecture** (every request through an entity and a use case, ports for everything): triples the files for a catalogue whose reads protect no invariant, and raises the bar for newcomers in a community project.
- **Slicing by layer** (`domain/`, `application/`, `infrastructure/` at the top): scatters each feature across the tree; feature-first keeps one feature in one place per crate.
- **One crate checked by a grep script**: keeps each feature in one folder, but aliases and fully qualified paths slip past a grep, while the compiler checks the crate graph.
- **`dyn` ports via `async-trait`**: an extra dependency and boxing for no benefit at this size. Ports are native `async fn` traits, and use cases are generic over them.
- **Read queries filling the HTTP DTO directly**: one struct fewer per read, at the cost of `infrastructure` depending on `http`.
- **Docs first, code later**: the only feature would contradict the docs, and new features copy code, not prose. The Problems feature was reshaped in the same change.

## Consequences

- A feature lives in two folders with the same name, `crates/domain/src/<feature>/` and `crates/api/src/<feature>/`, and a new feature copies the shape of `problems/` in both.
- A read repeats its fields in a read model and a response DTO, joined by a `From` in `http`: each adapter owns its representation, and a new column touches the SQL, both structs and the `From`.
- The bans in `deny.toml` are a list of framework crates, not an allowlist for `domain`. A framework crate missing from the list is caught in review and then added to it, and each ban's `wrappers` must name every real dependent of the banned crate, so a dependency bump can require an edit there.
- Not every rule is checked by a tool. That `infrastructure` imports nothing from `http`, that no feature imports another feature's layers, and that `application` code is not reached around inside the `domain` crate are checked in review; `ARCHITECTURE.md` says which mechanism holds each rule.
- The write path (use case, port, sqlx adapter, per-use-case error, 422 for a broken domain rule) was decided and documented before any write feature was asked for. The Members feature built it as `ARCHITECTURE.md` describes, and corrected that document where the code disagreed; the 422 waits for the first use case that answers a broken domain rule as an error status, since the forms of Member login answer one as a `303` back to their page.
- Clippy's `too_many_lines` and `cognitive_complexity` run at their default thresholds in the workspace lints, so a function that outgrows one level of abstraction fails `just check`.
- `GLOSSARY.md` does not gain the architecture's terms: they are not domain language.
- Revisit the read shortcut if a read starts to protect a rule, and the single `domain` crate if `application` grows enough to deserve its own.
