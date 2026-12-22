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
- Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333), as built:
  - **One check serves both steps.** A **Member** gives the **Repository's** address first and writes the rest after, so the host is asked in the first step, and its answer is stored and serves that Member's second step for an hour.
    Asking again in the second would spend the hosts' allowance twice, and reading the host's facts back from the form would trust the browser for them.
    Past the hour, or with no check of their own that found the **Repository** public, the Member is sent back to the first step.
    Saying that a **Solution** already on the site addresses a **Problem** stores nothing the host said, so that step needs no check.
  - **Checks are stored, and a Member has 20 a day**, in a rolling 24 hours, on their first day too, so that one person cannot spend the allowance everybody's posts depend on.
    A check is a row of `repository_checks`: the Member, the time, the host, the path asked for and what the host answered.
    It is stored before the host is asked, so it counts whatever the answer, a timeout and an error included; an address on no accepted host is refused before that and counts nothing.
    A check refused without a request, because the host's limit is spent, spends nothing: its row is deleted again.
    One that sent a request counts, even when that request spent the limit.
    The hourly cleanup deletes the rows a day old, and leaving the site deletes the Member's at once.
    There is no cap on checks across the site.
  - **The redirect rule.** A check follows one redirect, and only to the same scheme and host it asked; a second one, or one to anywhere else, is a host that could not answer.
    The 5 seconds cover both requests, and an answer past 1 MB is not read.
    A **Repository** is recognised by the host and its numeric id, so its old name and its new one lead to the same **Solution**.
  - **A spent limit is respected.** A host that says its limit is spent is not asked again before the time it names, or for a minute when it names none, since going on can get the site banned; the checks meanwhile are refused as a host that could not answer, and spend none of the Member's 20.
    This is kept in the process's memory, so a restart forgets it.
    Each check logs the host, the outcome, how long it took and the allowance left, never the path, which is how we learn whether production's outgoing address is shared; [the maintainer notes](../maintainers.md#when-the-hosts-of-repositories-stop-answering) say how to read it.
  - **The sample adapter.** `REPOSITORY_HOSTS` selects what answers: `live`, the default, asks the hosts, and `sample` answers from a fixed set of invented **Repositories** with no network, for the local stack and the tests, so neither depends on a host nor spends its allowance.
    Production sets no variable, and forgetting it can never let an invented **Repository** in.
  - **A Hidden Solution still holds its Repository.** Giving its address is refused as a **Solution** that is not available on the site (`solucion-no-disponible`), to its poster too: posting it again would undo the hide, and the answer does not say why.
    The host is asked first, so the check counts.
- Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): a **Member** may start from the **Repository** with no **Problem** named, and the check is the same one, first, with the same refusals and counted in the same 20 a day.
  A check answers for a **Repository** and not for a **Problem**, so one made on a **Problem's** page serves the form that starts from the **Repository**, and the other way round.
  A **Repository** that is a **Solution** anyone sees already leads to that **Solution's** page, where a Member says that it addresses another **Problem**, and no posting cap refuses it.
