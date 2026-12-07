# Research: licensing and governance options for a community OSS platform

Resolves [#5](https://github.com/redplanettribe/problem_repo/issues/5).
Researched 2026-12-07 against primary sources only.
This is not legal advice; it summarizes what the license texts and official docs say.

## Question

What are the practical implications of the licensing and governance options for a community-hosted OSS platform where people post **Problems** and find open-source **Solutions**?
Four sub-questions: license choice (AGPL-3.0, MIT, Apache-2.0), DCO mechanics on GitHub, Code of Conduct options (including Spanish), and GitHub community health files (org-level vs per repo).

## 1. License: AGPL-3.0 vs MIT vs Apache-2.0

### What each license requires

| | MIT | Apache-2.0 | AGPL-3.0 |
|---|---|---|---|
| Conditions (choosealicense.com) | License and copyright notice | License and copyright notice, State changes | Disclose source, License and copyright notice, Network use is distribution, Same license, State changes |
| Explicit patent grant | No | Yes | Yes |
| Source obligation when hosting a modified fork | None | None | Yes, to users interacting over the network |

Source for the conditions row: https://choosealicense.com/licenses/ (the "Patent use" permission is listed for Apache-2.0 and AGPL-3.0 but not for MIT).

**MIT.**
Its single condition is that "The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software" (https://opensource.org/license/mit).
A self-hoster of a modified fork owes nothing beyond keeping the notice in copies they distribute.
The FSF calls this license "Expat" and says it is "a lax, permissive non-copyleft free software license, compatible with the GNU GPL" (https://www.gnu.org/licenses/license-list.html#Expat).
The FSF also says "For substantial programs it is better to use the Apache 2.0 license since it blocks patent treachery" (same URL).

**Apache-2.0.**
Section 3 grants a patent license from each contributor, which terminates for anyone who starts patent litigation alleging the Work infringes (https://www.apache.org/licenses/LICENSE-2.0, section 3).
Section 4 conditions apply when you "reproduce and distribute copies": give recipients the license, mark modified files with "prominent notices stating that You changed the files", keep existing notices, and carry forward the NOTICE file if one exists (same URL, section 4).
A self-hoster who only runs a modified fork as a service, without distributing copies, does not trigger the section 4 conditions, because they are tied to distribution (inference from the section 4 wording).
Section 5 says contributions intentionally submitted are licensed under the same license "without any additional terms or conditions" unless stated otherwise, which is a built-in inbound=outbound rule (same URL, section 5).
The FSF says Apache-2.0 is "compatible with version 3 of the GNU GPL" but "not compatible with GPL version 2" (https://www.gnu.org/licenses/license-list.html#apache2).

**AGPL-3.0.**
The FSF describes it as GPLv3 "with an additional paragraph in section 13 to allow users who interact with the licensed software over a network to receive the source for that program" (https://www.gnu.org/licenses/license-list.html#AGPL).
Section 13 says: "if you modify the Program, your modified version must prominently offer all users interacting with it remotely through a computer network (if your version supports such interaction) an opportunity to receive the Corresponding Source of your version" (https://www.gnu.org/licenses/agpl-3.0.txt, section 13).
So the obligation is triggered by two things together: the operator modified the code, and other people use it over the network.
Running an unmodified copy does not trigger section 13 (same text, "if you modify the Program").
Private modifications that nobody else interacts with remain free of conditions: "You may make, run and propagate covered works that you do not convey, without conditions" (same text, section 2).
The definition of "convey" excludes plain network use: "Mere interaction with a user through a computer network, with no transfer of a copy, is not conveying" (same text, section 0), which is exactly the gap section 13 closes.
The FSF's stated rationale: without AGPL, a developer who modifies a server program "might very likely run it on his own server and never release copies", and the original project never gets those changes back (https://www.gnu.org/licenses/why-affero-gpl.html).
The FSF recommends "that developers consider using the GNU AGPL for any software which will commonly be run over a network" (https://www.gnu.org/licenses/license-list.html#AGPL).

### Dependency compatibility

- MIT/Expat and Apache-2.0 code can be combined into a GPLv3-family work, per the FSF compatibility statements above (https://www.gnu.org/licenses/license-list.html).
  Since AGPL-3.0 is GPLv3 plus section 13, an AGPL project can consume MIT and Apache-2.0 dependencies.
- AGPL-3.0 "is not compatible with GPLv2", and is only partially compatible with GPLv3: separate modules under each may be combined via section 13 of both licenses (https://www.gnu.org/licenses/license-list.html#AGPL; https://www.gnu.org/licenses/agpl-3.0.txt, section 13 second paragraph).
- Apache-2.0 is incompatible with GPLv2 (https://www.gnu.org/licenses/license-list.html#apache2), so a GPL-2.0-only dependency would be a problem for an Apache-2.0 or AGPL-3.0 project.
- The Rust ecosystem convention is dual "MIT OR Apache-2.0"; the Rust API Guidelines recommend it for "maximum compatibility with the Rust ecosystem" and warn that "Apache-only software cannot be used in some situations where most of the Rust runtime stack can" (https://rust-lang.github.io/api-guidelines/necessities.html#c-permissive).
  That guidance is about publishing reusable crates; it matters less for an application that is not meant to be a library dependency (inference).
- `cargo-deny` has a licenses check that "is used to verify that every crate you use has license terms you find acceptable", which is a way to enforce whatever policy is chosen in CI (https://embarkstudios.github.io/cargo-deny/checks/licenses/index.html).

### Effect on contributor and company participation

- Some companies ban AGPL outright.
  Google's published policy: "Code licensed under the GNU Affero General Public License (AGPL) MUST NOT be used at Google" and "we maintain an aggressively-broad ban on all AGPL software" (https://opensource.google/documentation/reference/using/agpl-policy).
  This affects employees contributing on company time and companies reusing the code; it does not prevent individuals from contributing (inference).
- Permissive licenses (MIT, Apache-2.0) let anyone, including a company, run a modified closed fork as a competing service without sharing changes, which is the outcome AGPL was designed to prevent (https://www.gnu.org/licenses/why-affero-gpl.html).
- Not verified: any primary-source data on how license choice changes contribution volume.
  I found no first-party study; claims either way in blogs are secondary and were not used.

### Relicensing later

With a DCO (no CLA), contributors keep their copyright and license their work under the repository license (see section 2), so the maintainer cannot later relicense contributed code unilaterally.
This follows from the DCO text, which only certifies the right to submit "under the open source license indicated in the file" (https://developercertificate.org/), and from Apache-2.0 section 5 / GitHub ToS D.6 inbound=outbound terms.
Going from permissive to AGPL later is still possible in the sense that MIT and Apache-2.0 code can be incorporated into an AGPL work, but the earlier permissive releases stay permissive (inference from the compatibility statements above).

## 2. DCO mechanics on GitHub

### What the DCO is

The Developer Certificate of Origin 1.1 is a four-clause certification, (a) to (d), that the contributor wrote the change or otherwise has the right to submit it under the project's open source license, and that the contribution record, "including all personal information I submit with it, including my sign-off", is public and kept indefinitely (https://developercertificate.org/).
Contributors certify it by adding `Signed-off-by: Name <email>` to each commit message, which `git commit -s` does automatically (https://github.com/dcoapp/app#how-it-works).
GitHub's own Terms of Service already add an inbound=outbound rule: "Whenever you add Content to a repository containing notice of a license, you license that Content under the same terms" (https://docs.github.com/en/site-policy/github-terms/github-terms-of-service, section D.6).
The DCO adds an explicit, per-commit provenance statement on top of that.

### Enforcement options

**DCO GitHub App (Probot DCO).**
- Installed from https://github.com/apps/dco on an org or selected repos; it "requires all commit messages to contain the `Signed-off-by` line with an email address that matches the commit author" (https://github.com/dcoapp/app).
- It creates a check on each PR; to block merges you must make it a required status check (same URL).
- By default it checks all commits "excluding bots and merges" (same URL).
- Optional `.github/dco.yml` settings: `allowRemediationCommits.individual` (author pushes a follow-up commit that signs off retroactively), `allowRemediationCommits.thirdParty` (someone signs off on the author's behalf), and `require.members: false` (skip org members whose commits are signed) (same URL).
- Users with write access get an override button that marks the check successful (same URL).
- Re-run with `@dcoapp recheck` in a PR review (same URL).
- The repo is active (not archived, last push 2026-12-06 per the GitHub API for `dcoapp/app`).

**CI-based check (GitHub Action or script).**
- There is no first-party GitHub DCO action; checks are community tools.
- Example: `dco-check` is a dependency-free Python script that checks each commit on a PR branch, can ignore merge commits, and can exclude bot emails (https://github.com/christophebedard/dco-check).
- Trade-off versus the App: the check lives in the repo's workflow file (versionable, no third-party app permission), but needs a full clone history and maintenance (inference from the dco-check README "How it works" section).

**GitHub's built-in signoff setting.**
"Require contributors to sign off on web-based commits" can be enabled per repo or by org owners at org level (https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/managing-the-commit-signoff-policy-for-your-repository).
It "only appl[ies] to commits made via the web interface"; command-line commits still need `--signoff` (same URL).
It complements, but does not replace, a PR check.

### Interaction with squash merges

- The DCO App and `dco-check` validate the commits on the PR branch, before merge (https://github.com/dcoapp/app; https://github.com/christophebedard/dco-check).
- On squash merge GitHub creates a new commit whose default message is "the commit title and message if the pull request contains only 1 commit" or "the pull request title and list of commits if the pull request contains 2 or more commits"; admins can instead choose "just the pull request title, the pull request title and commit details, or the pull request title and description" (https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/configuring-commit-squashing-for-pull-requests).
- Consequence (inference): if the squash message format is "PR title" or "PR title and description", the `Signed-off-by` trailers from branch commits will not appear on the commit in `main`, so the sign-off record lives on the PR (and its branch commits) rather than in `main`'s history.
  If the project wants sign-offs preserved in `main`, the "PR title and commit details" format is the one that carries commit bodies.
- Not verified: whether GitHub's "commit details" format reproduces trailers byte-for-byte, and whether the web-based signoff setting adds a `Signed-off-by` to squash-merge commits created in the UI.
  Neither docs page states this; it should be tested on a scratch repo before relying on it.

### Interaction with AI-assisted commits

- The DCO text has no AI-specific clause; clause (a) covers work "created in whole or in part by me" (https://developercertificate.org/).
  Whether AI output counts as "by me" is a legal question the DCO does not answer (not verified, and out of scope for primary sources).
- The most prominent primary-source policy is the Linux kernel's: "AI agents MUST NOT add Signed-off-by tags. Only humans can legally certify the Developer Certificate of Origin (DCO)", and the human submitter is responsible for "Reviewing all AI-generated code", licensing compliance, "Adding their own Signed-off-by tag", and "Taking full responsibility for the contribution" (https://docs.kernel.org/process/coding-assistants.html).
- The kernel also asks that tool use be noted in the changelog when "a meaningful amount of content ... was not written by a person in the Signed-off-by chain" (https://docs.kernel.org/process/generated-content.html).
- Some versions of the kernel doc define an `Assisted-by: AGENT_NAME:MODEL_VERSION [TOOLS]` trailer; the current `coding-assistants.rst` I fetched does not contain it, so the exact trailer format should be treated as unsettled (not verified for the current release).
- Practical mechanics with the DCO App (inference): the sign-off email must match the commit author, so an agent that commits under a bot identity fails the check unless bots are excluded, and an agent that commits under the human's identity with `-s` is the human certifying.
  The project needs an explicit rule for which of those is allowed.

## 3. Code of Conduct

### Contributor Covenant versions

- **3.0 is the latest version**, linked as "Latest Version" from the 2.1 page (https://www.contributor-covenant.org/version/3/0/code_of_conduct/).
  It has sections Our Pledge, Encouraged Behaviors, Restricted Behaviors, Reporting an Issue, Addressing and Repairing Harm, Scope, and Attribution, and is licensed CC BY-SA 4.0 (same URL).
  Its enforcement ladder is Warning, Temporarily Limited Activities, Temporary Suspension, Permanent Ban, with an emphasis on repairing harm (same URL).
- **2.1** uses the ladder Correction, Warning, Temporary Ban, Permanent Ban, adapted from Mozilla's enforcement ladder (https://www.contributor-covenant.org/version/2/1/code_of_conduct/).

### Spanish translations

- 3.0: "Código de Conducta para Contribuyentes, versión 3.0" at https://www.contributor-covenant.org/es/version/3/0/code_of_conduct/.
  This is the only Spanish entry on the translations index (https://www.contributor-covenant.org/translations/).
- 2.1: "Código de Conducta convenido para Contribuyentes", stating it "es una adaptación del Contributor Covenant, versión 2.1" (https://www.contributor-covenant.org/es/version/2/1/code_of_conduct/).
  It exists but is not listed on the translations index.

### What must be filled in

- 2.1: replace `[INSERT CONTACT METHOD]` in the Enforcement section (Spanish: `[INSERTAR MÉTODO DE CONTACTO]`), and the text commits "community leaders" to review complaints "promptly and fairly" and respect reporter privacy (https://www.contributor-covenant.org/version/2/1/code_of_conduct/; https://www.contributor-covenant.org/es/version/2/1/code_of_conduct/).
- 3.0: replace `[NOTE: describe your means of reporting here.]` (Spanish: `[NOTA: describa de qué manera se puede reportar aquí.]`) and review the `[NOTE: The remedies and repairs outlined below are suggestions ...]` block; the site says to search for `[NOTE` before publishing (https://www.contributor-covenant.org/version/3/0/code_of_conduct/; https://www.contributor-covenant.org/es/version/3/0/code_of_conduct/).
- Either way the project needs a reporting channel that is private and does not route only to the person being reported.
  With a single maintainer that is structurally impossible today, which is worth naming in the doc (inference).

## 4. GitHub community health files

### Community profile checklist

- The checklist "checks to see if a project includes recommended community health files, such as README, CODE_OF_CONDUCT, LICENSE, or CONTRIBUTING, in a supported location" (https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/about-community-profiles-for-public-repositories).
- The REST endpoint reports description, README, CONTRIBUTING, ISSUE_TEMPLATE, PULL_REQUEST_TEMPLATE, detected license and detected code of conduct, plus a `health_percentage` (https://docs.github.com/en/rest/metrics/community).
- For this repo today, `GET /repos/redplanettribe/problem_repo/community/profile` returns `health_percentage: 0` with every file `null`, including README and LICENSE (queried 2026-12-07).
- Issue templates only count when in `.github/ISSUE_TEMPLATE` (https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/about-community-profiles-for-public-repositories).
- Not verified: the exact current list of rows in the web UI checklist (for example whether SECURITY.md and content reporting appear as rows); the docs do not enumerate them.

### Org-level defaults (`redplanettribe/.github`) vs per repo

From https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/creating-a-default-community-health-file:

- Files that can be org-wide defaults: `ACCESSIBILITY.md`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, discussion category forms, `FUNDING.yml`, issue and pull request templates plus `config.yml`, `SECURITY.md`, `VULNERABILITY_REPORT.yml`, `SUPPORT.md`.
- The defaults live in a repo named `.github`, which "must be **public**".
- Locations inside it: issue templates in `.github/ISSUE_TEMPLATE`, discussion forms in `.github/DISCUSSION_TEMPLATE`, `FUNDING.yml` in `.github/`, everything else in the root, `.github/`, or `docs/`.
- Precedence: a repo's own file wins; GitHub looks in `.github/`, then root, then `docs/`, and falls back to the org `.github` repo only if the repo has none.
- Issue templates are all-or-nothing: if the repo has its own valid `.github/ISSUE_TEMPLATE`, none of the org defaults are used.
- **Cannot be a default:** "You cannot create a default license file"; each repo needs its own LICENSE.
- README and CODEOWNERS are not in the supported default list, so they are per repo.
- `redplanettribe/.github` does not exist today (GitHub API returned 404 on 2026-12-07).

## Implications for this project

These are inputs for the later grilling ticket, not decisions.

- **License fork in the road.**
  AGPL-3.0 directly addresses the scenario "someone self-hosts a modified copy of the platform for another city and keeps changes private", and the FSF recommends it for network software.
  The cost is that some companies (Google publicly) will not touch it, and that modified public deployments must offer source.
  Apache-2.0 is the permissive option with an explicit patent grant and built-in inbound=outbound; MIT is simplest but lacks the patent grant.
  All three can consume the MIT and Apache-2.0 dependencies that dominate the Rust and npm ecosystems; GPL-2.0-only dependencies would be a problem for Apache-2.0 and AGPL-3.0.
- **Relicensing is effectively one-way once contributors arrive.**
  With DCO and no CLA, the license chosen before opening the repo is the one the project lives with.
- **DCO enforcement.**
  The DCO App plus a required status check is the lowest-effort path; a CI script is the self-contained alternative.
  The squash-merge message setting decides whether sign-offs survive into `main`, which should be tested before choosing.
- **AI-assisted path.**
  The kernel precedent (only humans sign off, human takes responsibility, tool use disclosed) maps directly onto "AI-assisted contributions are first-class", but the project must pick a disclosure trailer and a rule for agent commit identities.
- **Code of Conduct.**
  Contributor Covenant 3.0 is current and has an official Spanish text that is listed on the translations index; 2.1 also has a Spanish text.
  A private reporting channel is required, and a solo maintainer cannot be an independent recipient yet.
- **Health files.**
  CODE_OF_CONDUCT, CONTRIBUTING, SECURITY, SUPPORT, issue forms, PR template and FUNDING can live once in a public `redplanettribe/.github` repo; LICENSE, README and CODEOWNERS must be per repo.
  Spanish-first CONTRIBUTING with an English summary works the same in either location.

## Open / unverified

- Whether the "PR title and commit details" squash format preserves `Signed-off-by` trailers exactly.
- Whether the web-based signoff setting signs off squash-merge commits made in the GitHub UI.
- The current canonical AI disclosure trailer in the Linux kernel docs (`Assisted-by` appears in some versions only).
- The exact rows of the community standards checklist in the web UI.
- Any primary-source evidence on how license choice affects contribution volume.
- Whether serving SSR JavaScript bundles to browsers counts as conveying under AGPL; the license defines conveying as enabling others to "make or receive copies" (https://www.gnu.org/licenses/agpl-3.0.txt, section 0), but I did not find an FSF statement applying that to web bundles.
