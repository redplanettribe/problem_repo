# Contributing

Thanks for helping build Problem Repository, a community catalogue where people in Quito post the **Problems** they have and find or request open-source **Solutions** to them, and talk about both in **Comments**.
This guide is everything you need to contribute without asking first: who decides what, where each kind of contribution goes, how to run and check the project, and how a pull request becomes a deploy.

Every contribution surface is in English: this guide, `AGENTS.md`, issues, pull requests, reviews, labels and Discussions categories.
Posts in the Problems and Solutions Discussions categories may be written in Spanish, and the site itself is in Spanish.

By taking part you agree to follow the [Code of Conduct](https://github.com/redplanettribe/.github/blob/main/CODE_OF_CONDUCT.md).

## Domain language

[`GLOSSARY.md`](GLOSSARY.md) defines the words the project uses, and code, issues and pull requests use them as defined there.
A **Problem** is a concrete need someone in the community has; a **Solution** is an open-source project that addresses one or more Problems.
An "issue" is always a GitHub issue about the platform, never a **Problem**.
[`docs/adr/`](docs/adr/) records the decisions behind the code; read the ones that touch the area you change.
[`ROADMAP.md`](ROADMAP.md) says what is being built now and what comes after, in order.
[`ARCHITECTURE.md`](ARCHITECTURE.md) says where each piece of code goes, which way dependencies point and how the code is written; read it before you write any.

## Where each contribution goes

| You want to | Go to |
|---|---|
| Propose a **Problem** or a **Solution** | [GitHub Discussions](https://github.com/redplanettribe/problem_repo/discussions), the Problems or Solutions category |
| Ask a question | Discussions, the Q&A category |
| Report a bug in the platform | The "Report a bug" issue form |
| Propose an improvement to the platform | The "Propose an improvement" issue form |
| Report a security vulnerability | [Private vulnerability reporting](https://github.com/redplanettribe/problem_repo/security/advisories/new), never a public issue or discussion |
| Chat in real time | The [WhatsApp group](https://chat.whatsapp.com/JgDXY8S0rKg0S3X5zkBv69) |

### Problems and Solutions go to Discussions, not issues

Until the platform can take them itself, **Problems** and **Solutions** are proposed in [GitHub Discussions](https://github.com/redplanettribe/problem_repo/discussions), never as issues.
Issues stay for work on the platform, and this keeps the word "issue" from meaning a **Problem**.

The Discussions categories are:

- **Announcements**: meetups and releases; only maintainers post here.
- **Problems**: a form asks what the **Problem** is, who has it, where in Quito, and any **Solutions** you already know.
- **Solutions**: a form describes a **Solution** and the **Problems** it addresses.
- **Q&A**: questions about the platform or how to contribute.
- **Polls**: a vote among the community.
- **Show and tell**: something you have built or done that the community may want to see.
- **General**: everything else.

There is no Ideas category: an improvement to the platform uses the "Propose an improvement" issue form.

### Issues

Blank issues are off, and every issue starts from one of two forms:

- **Report a bug** (`bug` and `needs-triage`).
- **Propose an improvement** (`enhancement` and `needs-triage`).

#### A bug in production

When the site shows its error page, "Algo salió mal" with "Error 500", the page also shows a code after "Código de referencia:".
That code is the request id: copy it into the bug form's "Request id" field.
You cannot see the production logs, but the maintainer can find your error in them with that id.

## Roles

There are two roles:

- **Contributor**: anyone who opens an issue, a discussion or a pull request, or reviews one.
  Someone who drives an AI agent is the Contributor for the agent's work.
- **Maintainer**: has write access, is on the `@redplanettribe/maintainers` team that CODEOWNERS names, triages issues, reviews and merges pull requests.

### The path to Maintainer

1. Contribute well over time: several merged pull requests and useful reviews of others'.
2. The current maintainers agree, all of them, to invite you.
3. A pull request adds you to [Maintainers](#maintainers) below, and you join the maintainers team.

A maintainer inactive for six months or more becomes emeritus and moves to the emeritus list.

### Maintainers

- @pedrodcsjostrom

Emeritus: none yet.

## Triage and claiming work

A maintainer triages every new issue from `needs-triage` to one of:

- `needs-info`: waiting on the reporter for more information.
- `ready-for-human`: fully specified, for a person to implement.
- `ready-for-agent`: specified well enough for an unattended AI agent to implement.
  It does not mean the issue is reserved for the maintainer: anyone may take it and drive an agent on it, or write it by hand.
- closed as `wontfix`.

Take only `ready-for-human` and `ready-for-agent` issues:

1. Comment on the issue that you want to take it.
2. A maintainer assigns it to you.
   Assignment is the lock: other contributors, and loops such as `ralph`, skip assigned issues.
3. A claim with no activity for 14 days is released, and the issue is unassigned.

A pull request for an issue that was never triaged may be closed and redirected to an issue first; trivial fixes, such as a typo, are welcome without one.

### `good first issue`

- Only on small, fully specified `ready-for-human` issues, with pointers to the files to change and a definition of done.
- One per person, as a first contribution.
- About three are kept open at a time.
- Never handed to an agent: it is for a person learning the codebase.

### Labels

`bug`, `enhancement`, `documentation`, `good first issue`, the five triage labels above and `wayfinder:*` (the maintainers' planning maps).
`migration-fix` is a maintainer's override for the migration check (see [Migrations](#migrations)).
Duplicates and invalid issues are closed with GitHub's close reasons, not labels.

## Run and check the project

Docker (with Compose) and [`just`](https://just.systems) are the only prerequisites; every toolchain runs in a container.
Linux, macOS and Windows via WSL2 are supported.

```sh
git clone https://github.com/<you>/problem_repo.git
cd problem_repo
just dev
```

`just dev` starts the stack, loads sample **Problems** and **Solutions**, filed under **Categories** and carrying **Tags**, **Members**, **Votes**, **Images**, an **Avatar** and threads of **Comments** with **Votes** on some, and prints the URL to open; the first run compiles the backend and takes several minutes.
The [README's command table](README.md#quickstart) explains the everyday recipes, and `just` on its own lists every one.

### The local database's locale

The local and CI databases run in the `C` locale with the `UTF8` encoding, because production's does ([ADR 0023](docs/adr/0023-search-folds-text-itself-and-every-database-runs-the-c-locale.md)): there `lower('JARDÍN')` is `jardÍn`, and a test of case folding on any other locale proves nothing about production.
A database server takes its locale when its data volume is created, so a volume older than this rule keeps the old one, and `just check-backend` stops before the tests and says so.
Run `just db-reset` once: it erases the local database server with all its data, creates it again in the `C` locale, applies the migrations and loads the seed.

### Logging in locally

The seed also creates three **Members**, `vecina`, `tendera` and `ciclista`, whose **Logins** are `<username>@example.test`, and some **Votes** by each, on **Problems**, on **Solutions** and on **Comments**.
Their **Public pages**, at `/miembros/<username>`, show each state the page has: `vecina` posted five **Problems**, one of them **Hidden**, which only she sees, marked "Oculto", and one edited, marked "Editado el", and three **Solutions**, one of them **Hidden** too; `tendera` posted 18 **Solutions** and the rest of the **Problems**, more than a page of them; `ciclista` posted nothing.
`vecina` has an **Avatar**, which her **Public page**, her `/perfil` and her **Comments** show, and `tendera` and `ciclista` have none.
Three of her **Problems** have **Images**: 1 has three, one tall and one wide, so it takes no more; 4 has one with a description, and the **Hidden** 3 has one, whose address answers 404 to anyone but her.
They are cleaned from the files in `backend/seeds/pictures/` as an upload is, and written to the image store's volume; the seed logs no upload, so the API still lets her add an **Image** to 2, 4 or 5.
Her **Solution** 2 has two **Images**, the second with a description, and takes one more; no other **Solution** has any.
The sample **Problems** are filed under **Categories** and carry **Tags**: 4 is under three **Categories** and carries six **Tags**, 12 is under "Otro", 16 under none, as a **Problem** from before **Categories** is; "sin respuesta" and "niñez" are carried by several, the **Hidden** 3 carries one of its own, `groseria` is a refused **Tag** and `huecos` is merged into `baches`.
The sample **Solutions** are in every state too: 1 addresses only the **Hidden** **Problem** 3; 2 addresses two **Problems**, with a licence and **Where to use it**; 3 was edited; 4 was posted by nobody; 5 has neither a licence nor **Where to use it**; and 6 is **Hidden**, so only `vecina`, who posted it, sees it.
Each is filed under one to three **Categories** of its own but 12, which has none, as one posted by the release before them; 2 carries six **Tags** and many carry none, "mapas", "sin conexión" and "datos abiertos" are carried by **Solutions** alone and "buses" by both kinds, and only the **Hidden** 6 carries "fotos".
15 and **Problem** 26 were posted together: the same poster, moment, **Categories** and **Tags**.
Seven **Solutions** have **Votes**, 4 the most, so ordered by **Votes** they come in another order than by newest; `vecina` voted for 4, 12 and 20.
7 to 22 are there for the lists and the search: `/api/v1/solutions` has a second page, and, by their own **Categories**, "Movilidad y transporte" holds several, "Economía y empleo" only 1, whose one **Problem** is **Hidden**, "Otro" none, and 7 is in two.
The comments of `backend/seeds/dev.sql` name the words to search for and what each finds.
**Problem** 1 has three **Solutions**, and 4, 5, 6 and 12 show none; `tendera` may undo that 2 addresses **Problem** 18, and `vecina` that 5 addresses **Problem** 20, though neither posted the **Solution**.
Four sample **Posts** have a thread of **Comments**, at the foot of their pages; `/problemas/4/comentarios/48` leads to a **Comment** on a second page.
Those of **Problem** 1 and **Solution** 2, both posted by `vecina`, have each state a **Comment** can be in: with **Replies**, by whoever posted the **Post**, posted by nobody, edited, with links, **Hidden** with a **Reply** in view and with none, and **Removed**, where a placeholder stays, with a **Reply** in view and with its only one **Hidden**.
The **Hidden** **Comments** directly under **Problem** 1 are `vecina`'s own, and those under **Solution** 2 are `tendera`'s, so `vecina` meets both what a **Member** sees of their own and what everyone else does.
**Problem** 4 has 23 **Comments**, more than a page of them, and the one **Comment** of **Problem** 11 has 100 **Replies**, the most it may have.
Some of these **Comments** have **Votes**, so the thread of **Problem** 1 opens in another order than it was written in: 14, the last written, comes first with 3, then 5 and 6, tied at 2, then 1, whose **Reply** 2 has 3, more than the **Comment** above it.
`vecina` voted for 14 and for that **Reply**, and for neither 5 nor 6.
Under **Solution** 2, the **Hidden** **Comment** 19 holds 2 **Votes**, which its thread tells nobody until `backend comment unhide` shows it again; under **Problem** 4 only 27 and 28, the first two, have any, so its pages, most voted first, stay in the order they were written.
A database seeded before these states were added keeps its old rows, since the seed updates none but the searched words of the sample **Problems** and **Solutions**, and skips a sample **Solution** whose number is taken or was **Removed**, and a sample thread whose **Post** has a **Comment** or had one **Removed**: run `just db-reset` to see them all.
The **Votes** on the sample **Comments** are the exception: `just seed` adds them to a sample thread already there.
To log in as `vecina`, press "Entrar", type that address, and read the **Login code** in the backend's logs with `just logs backend`: locally the API writes the code there instead of emailing it, so you need no AWS credentials.
Any other address gets a code the same way and, the first time, goes on to pick a **Username** and become a new **Member**.
Use Chrome or Firefox: the cookies are `Secure`, which those browsers accept on `http://localhost` and Safari does not.

### Pictures locally

Production keeps the pictures of **Images** and **Avatars** in a private bucket ([ADR 0024](docs/adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)); the local stack needs no bucket and no keys.
In `compose.yaml` the backend's `IMAGE_STORE` is `directory`, and `IMAGE_STORE_DIRECTORY` names `/srv/images`, where the Compose volume `image-store` is mounted, so each picture is a file on that volume.
`just db-reset` empties it with the database, and `just down` keeps it as it keeps the database.
`just prod-local` keeps its pictures on a volume of its own, `prod-image-store`, which it empties on every run as it starts its database empty.
The tests keep pictures in memory and need nothing but Postgres.

### Repositories locally

Posting a **Solution** is to ask GitHub, GitLab.com or Codeberg about its **Repository** ([ADR 0025](docs/adr/0025-posting-a-solution-asks-the-repositorys-host-and-is-refused-when-it-cannot-answer.md)); the local stack asks nobody and needs no network.
In `compose.yaml` the backend's `REPOSITORY_HOSTS` is `sample`, for `just dev` and `just prod-local` alike, and these invented **Repositories** answer in the hosts' place:

| Address | What answers |
|---|---|
| `https://github.com/minka-ec/mapa-basura` | A public **Repository**, licence `AGPL-3.0` |
| `https://github.com/minka-ec/farmacias-de-turno` | A public **Repository** with no licence |
| `https://github.com/minka-ec/alertas-de-lluvia` | A public **Repository**, licence `MIT`; its old name, `minka-ec/lluvia-quito`, answers the same |
| `https://gitlab.com/minka-ec/salud/turnos-medicos` | A public **Repository** in a subgroup, licence `Apache-2.0` |
| `https://codeberg.org/minka-ec/cortes-de-agua` | A public **Repository** with no licence, as Codeberg reports none |
| `https://github.com/minka-ec/sin-respuesta`, and the same path on the other two hosts | The host could not answer |
| `https://github.com/minka-ec/limite-agotado`, and the same path on the other two hosts | The host is not asked, as while its limit is spent: the **Member** reads the same, and the check does not count |
| `https://github.com/minka-ec/no-existe`, and any other address | There is no public **Repository** there |

The public ones above are no **Solution** of the seed, so each can be posted.
These are the sample **Solutions**' own, so giving one on a **Problem** it does not address leads to the confirmation that it does too, and giving one at `/publicar/solucion` leads to that **Solution's** page:

| Address | The sample **Solution** |
|---|---|
| `https://github.com/minka-ec/cuaderno-de-feria` | 1, licence `MIT` |
| `https://github.com/minka-ec/buses-en-vivo` | 2, licence `AGPL-3.0` |
| `https://gitlab.com/minka-ec/movilidad/paradas` | 3, in a subgroup, licence `GPL-3.0` |
| `https://codeberg.org/minka-ec/rutas-a-pie` | 4, with no licence |
| `https://github.com/minka-ec/fila-virtual` | 5, with no licence |
| `https://github.com/minka-ec/baches-a-la-vista` | 6, licence `Apache-2.0`; it is **Hidden**, so it is refused as not available on the site |
| `https://github.com/minka-ec/tablon-de-avisos` | 7, licence `MIT` |
| `https://github.com/minka-ec/yachay` | 8, licence `GPL-3.0` |
| `https://codeberg.org/minka-ec/goteras` | 9, with no licence |
| `https://gitlab.com/minka-ec/clima/lluvia-segura` | 10, in a subgroup, licence `AGPL-3.0` |
| `https://github.com/minka-ec/nombres-de-calles` | 11, licence `Apache-2.0` |
| `https://github.com/minka-ec/hora-de-dormir` | 12, with no licence |
| `https://gitlab.com/minka-ec/huertos/riego-por-turnos` | 13, in a subgroup, licence `GPL-3.0` |
| `https://codeberg.org/minka-ec/camino-sin-gradas` | 14, with no licence |
| `https://github.com/minka-ec/cancha-libre` | 15, licence `MIT` |
| `https://github.com/minka-ec/dia-de-recoleccion` | 16, licence `AGPL-3.0` |
| `https://github.com/minka-ec/acopio` | 17, with no licence |
| `https://codeberg.org/minka-ec/sombra-para-todos` | 18, with no licence |
| `https://gitlab.com/minka-ec/espacios/puertas-abiertas` | 19, in a subgroup, licence `MIT` |
| `https://github.com/minka-ec/llaves-del-mercado` | 20, licence `Apache-2.0` |
| `https://github.com/minka-ec/ramas-caidas` | 21, licence `MIT` |
| `https://github.com/minka-ec/cruce-seguro` | 22, with no licence |

The other value is `live`, for the real hosts; it is the default, so production does not set the variable, and any value but these two stops the backend at start.
No check asks a real host: the tests of `live` ask a server on your machine, which plays back the answers recorded in `backend/crates/api/tests/hosts/`.

Before you open a pull request, run:

```sh
just check
```

It runs every check CI runs, and you can run one part while you work:

| Command | What it checks |
|---|---|
| `just check-backend` | No `api` test file writing a table with SQL outside `tests/common/` but the schema tests, no outcome code written by hand in the `api` source, Rust formatting, clippy, the tests, fresh `.sqlx/` offline data, dependency licenses, bans and sources, squawk on new migrations |
| `just check-frontend` | The generated API types, no Route Handlers or Server Functions, ESLint, Prettier, TypeScript, the production build |
| `just check-workflows` | The GitHub workflows (actionlint, zizmor), the Renovate config, the issue forms and the scripts under `.github/` |
| `just check-infra` | Every Terraform root: `fmt`, `validate` and `terraform test` against mocked providers, no credentials needed; shellcheck and the tests of `infra/`'s scripts |
| `just check-docs` | Relative links and anchors in the Markdown files, and every `just` command quoted in the README, CONTRIBUTING and `AGENTS.md` |

After changing a SQL query, an API route or a migration, run `just gen` to rewrite the generated files (`.sqlx/`, `backend/openapi.json` and the TypeScript API types), and commit them.
Never edit generated files by hand.

## Pull requests

Outside contributors fork the repository; maintainers branch in it.
There is no branch naming rule.
Keep "Allow edits by maintainers" on, so a maintainer can push a small fix to your branch.

Fork pull requests get no secrets, and CI passes without them: the job that plans the production Terraform skips its plan with a notice, and a maintainer reviews that plan on a branch of the repository when it matters.

### The title is a Conventional Commit

Pull requests are squash-merged, so the title becomes the commit on `main`, and the required `pr-title` check enforces [Conventional Commits](https://www.conventionalcommits.org):

```text
<type>(<scope>): <summary>
```

- Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`, `ci`, `build`, `perf`.
- Scopes, optional, at most one: `backend`, `frontend`, `infra`, `docs`, `deps`.
- A `!` before the colon marks a breaking change, as in `feat(backend)!: ...`.

For example, `fix(frontend): show the Problem's Solutions`.
The commits on your branch are not checked against this format; only the title is.

### The template

The pull request template asks for:

- **Summary**: what the change does and why.
- **Linked issue**: `Closes #<issue>`.
- **How it was tested**: the checks you ran, at least `just check`, and what you tried by hand.
- **Screenshots**: before and after, for UI changes.
- **AI use**: none, partial or mostly, and the tool (see [AI-assisted contributions](#ai-assisted-contributions)).

And its checklist: the title is a Conventional Commit; every commit is signed off; you have read and understood every line; **Problem** and **Solution** are used as `GLOSSARY.md` defines them; docs and ADRs are updated if needed; migrations, if any, are compatible with the code in production and no migration already on `main` is changed.

### Sign off every commit (DCO)

The project is licensed [AGPL-3.0-only](LICENSE), and contributions are accepted under the [Developer Certificate of Origin](https://developercertificate.org) rather than a CLA ([ADR 0002](docs/adr/0002-agpl-and-dco.md)).
Every commit carries a `Signed-off-by` line with your name and email, which certifies the DCO; the DCO app checks it on every pull request, and the check is required.

```sh
git commit -s
```

If you forgot, fix it with `git commit --amend -s` or `git rebase --signoff main` and force-push your branch, or push a remediation commit that signs off for the earlier ones, which the DCO app accepts for your own commits.
Commits made in GitHub's web editor need the sign-off too.

Only a human signs off:

- An AI agent commits under the identity of the human driving it, and may add that human's sign-off itself, with `git commit -s`.
- That human certifies the DCO by reviewing the commits before they leave their machine, that is, before pushing them.
- An agent never signs off under its own identity, and no commit carries an agent's `Signed-off-by` or `Co-Authored-By`.

### Migrations

Migrations follow expand/contract and are immutable once applied in production ([ADR 0007](docs/adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).

- Every deploy runs the new migrations first, while the previous version is still serving, and a rollback runs an older image against the newer schema.
  So every migration must work with the code that is in production now.
- A destructive change (a drop, a rename, a type change, `NOT NULL` without a default) is split across two pull requests that deploy separately: **expand** (add the new shape), ship code that no longer needs the old shape, then **contract** (remove it).
- The contract step silences squawk's rule with `-- squawk-ignore <rule>` and a one-line justification.
- A migration already on `main` is never edited, renamed or deleted: fix forward with a new one.
  CI's `migrations-immutable` check fails when a pull request changes one, and only a maintainer's `migration-fix` label overrides it, for a migration that failed in production and never applied there.
- Expand/contract applies to environment variables too: add the new one before the code that reads it, and remove the old one only once no deployed code reads it.
- `just check` lints the migrations your branch adds with squawk, and CODEOWNERS sends every change under `backend/migrations/` to the maintainers.

### Changing the Privacy notice

The **Privacy notice** is `frontend/app/privacidad/page.tsx`, with its text in `frontend/messages/es.json`, and a **Member** consents to one version of it ([ADR 0014](docs/adr/0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md)).
Which kind of change you make decides what else the pull request touches.

A change that only fixes wording, such as a typo or a clearer sentence, moves `EFFECTIVE_FROM` in that page, the date behind "Vigente desde", and nothing else, with one exception.
Taking out of the notice that a feature has not arrived, once it has, is such a change too, and also rewrites `ConsentPage.change` in `frontend/messages/es.json` when that sentence says the feature is still to come; `CHANGED_ON` stays as it is.

A material change, which is a new purpose, a new kind of data or a new recipient, also asks every **Member** to accept the notice again, so in the same pull request:

1. Move `EFFECTIVE_FROM`, as above.
2. Add 1 to `CONSENT_VERSION` in `backend/crates/api/src/members/consent.rs`.
   The API holds no other copy, and `GET /api/v1/me` reports every **Member** whose consent is to a lower number.
3. Write the same number as the `consent_version` of each seeded **Member** in `backend/seeds/dev.sql`; a test fails until you do.
4. Set `CHANGED_ON` in `frontend/app/privacidad/aceptar/page.tsx` to the day the change takes effect, and rewrite `ConsentPage.change` in `frontend/messages/es.json` to say what changed, in a few words that finish the sentence "Cambiamos el Aviso de privacidad el <date>: ...".
   That page is what a **Member** sees on their next visit, and it is the only place that tells them what they are accepting.

Never lower `CONSENT_VERSION` and never bump it for a wording fix: every **Member** would be stopped and asked for a consent the site already has.
To see the re-consent page on the local stack, log in as `vecina` and set her `consent_version` to a lower number in the local database (`UPDATE members SET consent_version = 0;`); `just db-reset` puts it back.

### Changing the Posting rules

The **Posting rules** are `frontend/app/normas/page.tsx`, with their text in `frontend/messages/es.json` under `PostingRules`.
A **Member** never consents to them and the API holds no version of them, so any change, wording or material, moves `EFFECTIVE_FROM` in that page, the date behind "Vigentes desde", and never touches the consent version or the re-consent page.
A change that also alters what the **Privacy notice** says about posting changes the **Privacy notice** too, as above, in the same pull request.

## AI-assisted contributions

AI-assisted contributions are welcome, and disclosing them is required, without stigma:

- Fill in the template's **AI use** section: none, partial or mostly, and the tool.
  There is no commit trailer for it.
- You, the human contributor, must have read and understood every line, run the checks locally, and answer review questions yourself.
- An undisclosed pull request that was obviously not reviewed by its author may be closed.
- Anyone may drive an agent on a `ready-for-agent` issue once it is assigned to them; the agent works only on issues assigned to its human.
- [`AGENTS.md`](AGENTS.md) (also `CLAUDE.md`) tells your agent the commands, the commit and sign-off rules and the glossary.
  Point your agent at it.

## Review and merge

`main` is protected, for everyone, maintainers and admins included: every change goes through a pull request; the required checks are `ci-ok` (every CI job), `pr-title` and DCO; the branch must be up to date with `main`; history is linear; every conversation must be resolved; and force-pushes are blocked.
Merges are squash-only, with the PR title and the commit details as the message, and the head branch is deleted on merge.

**Now, with one maintainer**: no approval is required, so the maintainer merges their own pull requests on green checks.
Every outside pull request still waits for the maintainer's review, by convention.

**With a second maintainer**: one approval from a code owner will be required, a push dismisses earlier approvals, and nobody merges their own pull request except an emergency security fix, which is reviewed afterwards.
The author merges once approved.

### Every merge deploys

Every merge to `main` deploys the merged tree to https://soluciones.redplanettribe.org ([ADR 0008](docs/adr/0008-every-merge-to-main-deploys-the-tested-tree.md)), docs-only changes included.
Because a branch must be up to date before it merges, the tree on `main` is exactly the tree CI tested, and CI does not run again.
The `deploy` workflow then, in order and each step only if the one before passed:

1. builds and pushes the production image,
2. applies `infra/production/` with Terraform, so new environment variables exist before the code that reads them,
3. deploys that image by digest; Sevalla runs the new migrations first, and if they fail the previous version keeps serving,
4. smoke-checks the public URL.

A failed step turns `main` red, and nothing retries or reverts on its own: the fix is a new pull request.
Merge only what you are ready to see live, and stay around after merging until the deploy is green.
The [README's Deploys section](README.md#deploys) covers the flow in detail, what to do when a deploy fails and how a maintainer rolls back.

## Communication

- [GitHub Discussions](https://github.com/redplanettribe/problem_repo/discussions) is the place for anything asynchronous; meetups are announced in its Announcements category.
- The [WhatsApp group](https://chat.whatsapp.com/JgDXY8S0rKg0S3X5zkBv69) is for real-time chat.
  A decision made in the chat counts only once it lands in an issue or a discussion.
- Security vulnerabilities go to [private vulnerability reporting](https://github.com/redplanettribe/problem_repo/security/advisories/new).
- Code of Conduct concerns go to info@redplanettribe.org, as the [Code of Conduct](https://github.com/redplanettribe/.github/blob/main/CODE_OF_CONDUCT.md) describes.
