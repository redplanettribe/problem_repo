# AGPL-3.0-only with DCO sign-off, humans only

The whole monorepo is licensed AGPL-3.0-only, contributions are accepted under a Developer Certificate of Origin (DCO) rather than a CLA, and only humans may sign off.
The platform is network software for a community, and the risk we care about is someone running a modified, closed copy as a competing service; AGPL section 13 is written for exactly that case.
We accept that some companies (Google publicly) ban AGPL, since corporate contributors on company time are not our expected contributor base.

## Considered Options

- **Apache-2.0**: permissive with a patent grant, but allows closed hosted forks.
- **MIT**: simplest, but no patent grant and the same closed-fork gap.
- **AGPL-3.0-or-later**: rejected to avoid delegating future license terms to the FSF.
- **CLA instead of DCO**: would keep the option to relicense, at the cost of contributor friction and legal overhead we do not want.

## Consequences

- With DCO and no CLA, contributors keep their copyright, so this license is effectively permanent once outside contributions land.
- Every commit carries `Signed-off-by`, enforced by the DCO GitHub App as a required check, with web-commit sign-off required at org level.
- AI agents never sign off: an agent commits under the human contributor's identity and that human signs off, certifying the DCO and taking responsibility for the change (following the Linux kernel's coding-assistants policy).
  Amended 2026-12-07: the agent may add that human's sign-off itself (`git commit -s` under the human's identity), and the human certifies the DCO by reviewing the commits before they leave their machine (for `ralph`, before `ralph publish`).
  An agent never signs off under its own identity.
- Dependencies must be AGPL-compatible; GPL-2.0-only dependencies are not allowed (enforceable with `cargo-deny` and an npm equivalent).
