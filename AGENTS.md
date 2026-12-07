# problem_repository

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues on redplanettribe/problem_repo, managed via the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the default five-label vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one root `GLOSSARY.md` plus `docs/adr/`. See `docs/agents/domain.md`.

<!-- ralph:begin. Written by `ralph setup`, which refreshes everything up to ralph:end. -->
## ralph

This project runs [ralph](https://github.com/pedrodcsjostrom/ralph), which implements a spec's tickets unattended, one at a time, with Claude Code.
Run it through the wrapper at the root, `./ralph`; `./ralph help` documents every command, the configuration in `.ralph/config` and the project rules in `.ralph/rules/`.
Issues, specs and tickets live on GitHub, as `docs/agents/issue-tracker.md` describes.
<!-- ralph:end -->
