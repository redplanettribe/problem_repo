# Posting a Solution asks the Repository's host and is refused when it cannot answer

A **Solution** has exactly one **Repository** and no two **Solutions** share one, and a pasted address cannot carry that rule: it may be mistyped, private, or the old name of a renamed **Repository**.
So when a **Member** posts a **Solution**, the API makes one anonymous call to the host's own API, and stores what the host answers: the host, its numeric id for the **Repository**, the canonical path and the licence it detects, if any.
A renamed **Repository** answers with a redirect, which the API follows once and only on the same host.
The numeric id is the identity of a **Repository**, because it is the only thing that survives a rename.
Only GitHub, GitLab.com and Codeberg are accepted, so the API always calls a constant host and never an address a **Member** typed, which keeps the loopback API of [ADR 0003](0003-nextjs-fronts-rust-in-one-container.md) out of reach.
When the host does not answer within 5 seconds, or its anonymous limit is spent, the post is refused and the **Member** is asked to try again in a few minutes: posting a **Solution** depends on a third party, on purpose.

## Considered Options

- **Checking only the shape of the address**: no outside dependency, but typos and private **Repositories** get in, and a renamed **Repository** can be posted twice.
- **Accepting the post unverified when the host cannot answer, with or without a later check**: posting never fails, but an unverified **Solution** has no numeric id, so duplicates enter through the one door the check guards, and a later check needs a background job and a state for a **Solution** nobody has confirmed.
- **Accepting any host**: welcomes a self-hosted Gitea or a university GitLab, but the API would request an address a **Member** chose, which needs address blocking, DNS pinning and redirects off, and an unknown host can be neither normalised nor asked for an id.
- **Requiring a detected open-source licence**: the hosts report one guess from the `LICENSE` file and often none (`torvalds/linux` reports `NOASSERTION`, Codeberg reports nothing), so it would refuse real open-source projects.
- **Checking every Solution again on a schedule**: would notice a deleted **Repository**, but does not fit the anonymous limits (60 requests an hour on GitHub and GitLab.com).

## Consequences

- A **Repository** being public is the whole test of "open source" at posting; the detected licence is shown when there is one and nothing is shown when there is none.
  A **Solution** that turns out not to be open source is handled by a report.
- Archived, forked and empty **Repositories** are accepted, and a fork is a different **Repository** with its own id.
- Nothing is checked again after posting, so a **Solution** may point at a **Repository** that has since been renamed, deleted or made private; the stored address keeps redirecting after a rename until someone reuses the name.
- A private **Repository** and a missing one answer alike, so the site can only say "No encontramos un repositorio público en esa dirección."
- Adding a host to the list is a small change; removing one strands the **Solutions** already posted from it.
- Whether the production app's outgoing address is shared with other tenants, which decides whether the 60 requests an hour are really ours, is unverified; a token for the host raises the limit if it is not.
