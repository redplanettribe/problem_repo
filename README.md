# Problem Repository

Un catálogo comunitario donde las personas de Quito publican los problemas que tienen y encuentran o piden proyectos de código abierto que los resuelvan.
Este repositorio contiene la plataforma: una API en Rust sobre Postgres y un sitio en Next.js en español.

A community catalogue where people in Quito post the **Problems** they have and find or request open-source **Solutions** to them.
This repository holds the platform: a Rust API over Postgres and a server-rendered Next.js site in Spanish.
`GLOSSARY.md` defines the domain language and `docs/adr/` records the decisions behind the code.

## Quickstart

Docker (with Compose) and [`just`](https://just.systems) are the only prerequisites; every toolchain runs in a container.
Linux, macOS and Windows via WSL2 are supported.

```sh
git clone https://github.com/redplanettribe/problem_repo.git
cd problem_repo
just dev
```

`just dev` copies `.env.example` to `.env`, builds and starts the stack, waits until it is ready, loads sample **Problems** and prints the URL to open.
The first run compiles the backend from scratch and takes several minutes.
Edit the ports in `.env` if they clash with something else on your machine.

| Command | What it does |
|---|---|
| `just wait-ready` | Block until every service answers its readiness check |
| `just check` | Run every check CI runs: formatting, lints, type checks, tests, the production build, dependency licenses, bans and sources, new migrations, the GitHub workflows and the Terraform roots |
| `just check-advisories` | Check `Cargo.lock` against the RustSec advisories; CI runs it when `Cargo.lock` changes and daily |
| `just check-infra` | Check every Terraform root under `infra/`: `fmt`, `validate` and `terraform test` against mocked providers, no credentials needed |
| `just lock-infra` | Rewrite each root's `.terraform.lock.hcl` for linux_amd64, darwin_arm64 and linux_arm64 after bumping a provider pin |
| `just logs` | Follow the logs of every service; `just logs backend` follows one |
| `just gen` | Write the generated files (the `.sqlx/` offline query data, `backend/openapi.json` and the TS API types) to the checkout |
| `just seed` | Load the sample **Problems** again; running it twice changes nothing |
| `just db-reset` | Drop the local database and rebuild it from the migrations and the seed |
| `just prod-local` | Build the production image and run it on `PROD_WEB_PORT` (8080) against an empty database, migrating first as a deploy does; `--seed` loads the sample **Problems** |
| `just smoke <url>` | Check a running site: readiness, the home page's title and meta tags, and the version `/api/health/live` reports |
| `just down` | Stop the stack, keeping its volumes, and the `prod-local` one |

`just` on its own lists every recipe.

## License

[AGPL-3.0-only](LICENSE).
Contributions are accepted under the Developer Certificate of Origin; see [ADR 0002](docs/adr/0002-agpl-and-dco.md).
