# Solutions carry their own Categories, Tags and Votes

A **Solution** was built as an answer hanging off a **Problem**: it had no **Category**, no **Tag** and no **Vote**, and its list narrowed by the Categories of the Problems it addresses ([ADR 0026](0026-maintainers-define-categories-and-members-create-tags.md)).
The site now presents Solutions at the same level as Problems, so a Solution is filed under one to three Categories and carries up to six Tags of its own, chosen by the **Member** who posted it under the rules a Problem's follow, and a Member may cast one **Vote** on it.
This supersedes the part of ADR 0026 that says Solutions carry neither, and its amendment of 2026-12-17 on how the list of every Solution narrows; the rest of ADR 0026 stands and now reads for both kinds of post.
Decided 2026-12-20, before any spec builds it.

## Considered Options

- **Keep borrowing from the Problems a Solution addresses**: nothing for the poster to choose or keep up to date, but the Solutions list could never narrow by a Tag or be ordered, a Solution whose Problems are **Removed** fell out of every narrowed list, and a Solution stayed visibly second to a Problem.
- **A separate mark for Solutions, such as "it works for me"**: says more than a Vote, but it is a second concept with its own rules, and it shuts out a Member who has not installed the Solution; one Vote with two readings keeps one set of rules.
- **A Vote on a Solution for one Problem it addresses**: tells a good match from a poor one, but the pairing has no noun in the glossary and would need one; a maintainer already ends a poor match with `stop-addressing`.

## Consequences

- A Vote reads differently on each kind: on a Problem it says the Problem deserves a Solution, on a Solution that it deserves to be used.
  Neither claims experience: not that the Member has the Problem, nor that they have used the Solution.
  Everything else about a Vote is the same for both: one per Member, withdrawn at will, none against, erased when the Member leaves the site, refused to a **Blocked** Member.
  Amended 2026-12-28, by [issue #466](https://github.com/redplanettribe/problem_repo/issues/466): a **Comment**, a **Reply** included, takes the same **Vote** with a third reading, that it deserves to be read, which claims neither that the Member agrees with it nor that it is true.
  The same rules hold, and a Member may vote for their own Comment as for their own post.
  Unlike the lists of posts, a thread is ordered by Votes unless the reader asks for the newest ([ADR 0029](0029-a-reply-hangs-under-a-comment-and-a-comments-address-redirects-into-its-posts-page.md)).
- A Solution's Categories and Tags are stored on the Solution and may differ from those of the Problems it addresses; the posting form fills them in from the Problem and the Member may change them.
  Editing a Problem's Categories no longer changes which list a Solution appears in.
- The list of every Solution narrows by the Solution's own Category and Tag and is ordered by newest or by Votes, as the list of Problems is; a Solution that addresses no Problem anyone sees keeps its place in the narrowed lists.
- Tags are one pool for both kinds: a Tag exists while a Problem or a Solution that can be seen carries it, a refusal or a merge applies to both, and a Member's cap on new Tags a day counts both.
  As built, a Tag that only **Hidden** posts carry keeps its row, so showing one again brings its Tags back, but nobody finds it: it narrows no list.
- When this was decided no Solution was on the site, so none is given Categories after the fact; the sample Solutions of the local stack are.
- Hard to reverse once Members have voted and tagged: dropping either erases their work.
