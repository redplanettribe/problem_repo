# Problem Repository

Un catálogo comunitario donde las personas de Quito publican los problemas que tienen y encuentran o piden proyectos de código abierto que los resuelvan.
Este repositorio contiene la plataforma: una API en Rust sobre Postgres y una página en Next.js, todo en español.

A community catalogue where people in Quito post the **Problems** they have and find or request open-source **Solutions** to them.
This repository holds the platform: a Rust API over Postgres and a server-rendered Next.js frontend.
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
| `just check` | Run every check CI runs: formatting, lints, type checks and tests |
| `just logs` | Follow the logs of every service; `just logs backend` follows one |
| `just gen` | Write the generated files (the `.sqlx/` offline query data) to the checkout |
| `just seed` | Load the sample **Problems** again; running it twice changes nothing |
| `just db-reset` | Drop the local database and rebuild it from the migrations and the seed |
| `just down` | Stop the stack, keeping its volumes |

`just` on its own lists every recipe.

## License

[AGPL-3.0-only](LICENSE).
Contributions are accepted under the [Developer Certificate of Origin](https://developercertificate.org): sign off every commit with `git commit -s` ([ADR 0002](docs/adr/0002-agpl-and-dco.md)).
