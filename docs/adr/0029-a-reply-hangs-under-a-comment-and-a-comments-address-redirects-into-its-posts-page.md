# A Reply hangs under a Comment and a Comment's address redirects into its Post's page

A **Comment** is read on the page of its **Post**, never on a page of its own, and a **Reply** records only the **Comment** it hangs under.
The thread is one level deep: a **Comment** and, under it, its **Replies** in the order they were written.
Answering a **Reply** adds one more **Reply** under the same **Comment**; which **Reply** it answered is not stored, and is said, if at all, in its text.

Every **Comment**, a **Reply** included, gets a short public number from one sequence across the whole site, for **Problems** and **Solutions** together.
As with a **Post's** number ([ADR 0018](0018-a-posts-address-is-a-number-with-a-decorative-slug.md)), it sits beside the UUID, is assigned at writing, never changes, is never reused, and gaps are allowed.

Where a **Comment** is read is a page of the thread and a fragment, `/problemas/123-no-hay-agua?pagina=3#comentario-4567`, and that is the address behind the date shown on it.
The page can change, because **Votes** order the thread and because **Comments** before it can be removed, so the address that is stored, sent or reported is another one, `/problemas/123/comentarios/4567` or `/soluciones/45/comentarios/4567`, which shows nothing itself and redirects:

- to the page of the thread that holds the **Comment** now, in the default order, at its fragment; a **Reply** leads to the page of the **Comment** it hangs under, at the **Reply's** own fragment;
- to the same address under the right **Post** when the **Comment** hangs under another one, as an outdated slug redirects today;
- to nothing, the same 404 for all, when the number was never assigned or the **Comment** or its **Post** is not visible to this reader.

The redirect to the page of the thread is temporary, since the page it names can change; only the number is promised.
It is a page that redirects while rendering, not a Route Handler, so [ADR 0001](0001-nextjs-as-thin-ssr-frontend.md) stands.

A thread opens with the most voted **Comments** first, equal counts oldest first, and a link orders it by newest instead, decided in [issue #466](https://github.com/redplanettribe/problem_repo/issues/466).
The order is of **Comments** alone: **Replies** keep the order they were written in, whatever their **Votes**, because they answer each other and which answers which is not stored.

## Considered Options

- **A tree of Replies, each recording the one it answers**: keeps who answered whom, but a deep thread is hard to read on a phone and its forms hard to place without JavaScript, and the sites studied in [issue #462](https://github.com/redplanettribe/problem_repo/issues/462) that keep a tree give each **Reply** a page of its own.
- **One level deep on the page, with the answered Reply recorded anyway**: leaves a tree possible later, at the cost of a column nothing reads and of rules for when the answered **Reply** is removed.
- **A page for each Comment, holding its Replies**: a stable address with no redirect, but the reader leaves the **Post** to follow a conversation; it was variant B of the prototype in [issue #463](https://github.com/redplanettribe/problem_repo/issues/463), and was not chosen.
- **Only the address with the page and the fragment**: nothing to build, but a link kept in a **Report** or a **Notification** lands on the wrong page once a **Vote** reorders the thread or an earlier **Comment** is removed.
- **A number within each Post**: reads well ("comentario 3"), but needs a counter locked on every write, and the address would not be unique without the **Post** in it.
- **Oldest first, with Votes only shown**: a **Comment** keeps its place and a thread reads as a conversation, but a good **Comment** on a late page stays there unread.
- **Equal counts newest first, as in the lists of posts**: one tiebreak for the whole site, but most **Comments** have few **Votes**, so a quiet thread would read backwards.

## Consequences

- Who answered whom among the **Replies** of one **Comment** is never known to the site, so turning the thread into a tree later starts with every existing **Reply** at the first level: hard to reverse.
- A **Report** about a **Comment**, and whatever later tells a **Member** they were answered or mentioned, carries the redirecting address and never the page.
- A **Vote** can move a **Comment** to another page, so whatever leads back to one, after writing, voting or logging in, works out its page at that moment; someone paging while **Votes** arrive may meet a **Comment** twice or miss one, as in the lists of posts.
- The numbers can be guessed and show how many **Comments** exist, which the counts in the lists show already; one that is not visible answers like one never written.
- A page of the thread counts 20 **Comments** and shows every **Reply** of each, so its size is bounded only because a **Comment** takes at most 100 **Replies**; the cap is a constant in code.
- The redirecting address is not indexed and is not a canonical link; the **Post's** page stays the only indexed place a **Comment** is read.
