# The maintainer's agent setup

This is the setup the maintainers' own agents and skills use: their issue tracker, triage labels, domain docs and the `ralph` loop.
A contributor's agent does not need it; the root [`AGENTS.md`](../../AGENTS.md) is written for those.
A maintainer's agent reads this file through the one-line pointer at the end of `AGENTS.md`.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues on redplanettribe/problem_repo, managed via the `gh` CLI. See [`issue-tracker.md`](issue-tracker.md).

### Triage labels

Uses the default five-label vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`).
See [`triage-labels.md`](triage-labels.md).

### Domain docs

Single-context: one root `GLOSSARY.md` plus `docs/adr/`.
See [`domain.md`](domain.md).

## ralph

This project runs [ralph](https://github.com/pedrodcsjostrom/ralph), which implements a spec's tickets unattended, one at a time, with Claude Code.
Run it through the wrapper at the root, `./ralph`; `./ralph help` documents every command, the configuration in `.ralph/config` and the project rules in `.ralph/rules/`.
Issues, specs and tickets live on GitHub, as [`issue-tracker.md`](issue-tracker.md) describes.

`ralph setup` writes its own section, between `ralph:begin` and `ralph:end` comments, into `CLAUDE.md`, which is a symlink to the root `AGENTS.md`.
After running it, move that section's text here and take it out of `AGENTS.md`, so contributors' agents never read it.
