# Maintainers define Categories and Members create Tags

A **Problem** is filed under one to three **Categories** and carries up to six **Tags**.
The Categories are a short list that maintainers define and change by pull request; a Tag is free text that the **Member** who posted the Problem types, and a Tag nobody has used before comes into being when it is typed.
Two Tags that differ only in capitals or accents are the same Tag, by the folding [ADR 0013](0013-usernames-are-unique-on-a-folded-form-and-never-reused.md) uses for a **Username**.
The site has no moderator role and no moderation pages, so a bad Tag is dealt with from the command line: a maintainer removes it from every Problem and refuses it from then on, or merges it into another Tag.
The design is resolved in [issue #185](https://github.com/redplanettribe/problem_repo/issues/185).

## Considered Options

- **Categories only**: nothing new for a Member to publish and nothing to moderate, and keyword search ([ADR 0023](0023-search-folds-text-itself-and-every-database-runs-the-c-locale.md)) already finds a word in a title or description; but the people who have the Problems could not name a subject the maintainers did not foresee, and a barrio or a recurring theme would have no address to browse.
- **A second curated list of Tags**: no moderation either, but it is a longer Category list under another name, and every missing Tag waits on a pull request.
- **Tags added by any Member, not only the poster**: more hands to classify the catalogue, but a second write path with its own caps and its own undo, on a post that is not the Member's; it can be added later without undoing this.
- **A structured place (parroquia or administración zonal) beside them**: a clean filter by place, but a third device on the posting form when a Tag can already name a barrio; **Place** stays free text.
- **Exactly one Category per Problem**: unambiguous counts, but many Problems sit across two subjects, and forcing one hides them from the other's list.

## Consequences

- A Tag is text a Member publishes, so it falls under everything a post does: a **Report** on a Problem covers its Tags, and a **Hidden** or **Removed** Problem's Tags are out of sight with it.
- A Tag exists only while a Problem that can be seen carries it; there is no page for a Tag nobody uses and no page listing every Tag.
- A refused Tag stays refused: the list of them is what makes a maintainer's removal stick, and it is kept on the folded form.
- Merging is the only tool against near-duplicates that folding does not catch ("basuras" and "basura"); it is a maintainer's judgement, taken by hand.
- Editing a post has no cap, so creating Tags gets its own: a Member may create 20 Tags a day that nobody has used before, and reusing an existing Tag is free.
- Tags belong to the Problem: they stay when the Member who posted it leaves the site, and are erased when it is Removed.
- A Category has a fixed slug that never changes and a Spanish name that may; one is added or renamed by pull request and never deleted while a Problem is filed under it.
  "Otro" is a Category chosen alone, and it shows maintainers which Categories are missing.
- Lists filtered by a Category are indexed and in the sitemap; lists filtered by a Tag are `noindex` and out of it, so a refused word does not linger in a search engine.
- **Solutions** carry neither: the list of every Solution narrows by the Categories of the Problems a Solution addresses.
  No longer so since 2026-12-21: a **Solution** carries both, and its list narrows by its own ([ADR 0027](0027-solutions-carry-their-own-categories-tags-and-votes.md)).
- Hard to reverse once Members have tagged: dropping Tags would erase their work, and turning them into a curated list means judging every Tag in use.
- Amended 2026-12-14, by [spec #311](https://github.com/redplanettribe/problem_repo/issues/311), which built this record and settled what it left open:
  - **A merge is remembered.** `backend tag merge --from <tag> --into <tag>` records the first Tag's folded form as standing for the second, so a Member who types it later gets the second, silently and free of the cap on new Tags; otherwise the next poster would undo the merge.
    A later merge of the second into a third moves the first along with it, and merging the second back into the first reverses it: the second then stands for the first.
    The Tag merged into need not exist, so a merge is also how a maintainer fixes the spelling a Tag shows; it may not be a refused Tag.
  - **A refusal can be undone.** `backend tag allow --tag <tag>` forgets a refusal of `backend tag refuse`, so a maintainer's mistake is not permanent; it puts the Tag back on no Problem.
    None of the three commands sets a Problem's "Editado el" mark: its poster did not edit.
  - **A Tag's row goes with its last Problem.** When an edit or a removal takes a Tag off the last Problem that carried it, **Hidden** ones counted, its row is deleted in the same transaction, since a Tag can hold a name; the hourly cleanup deletes any Tag no Problem carries that a transaction left, such as after a rollback to an older release.
    So a Tag's own row cannot be counted for the cap of 20 new Tags a day, which counts a log instead ([ADR 0019](0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
  - **The letters a Tag may hold** are `a` to `z`, `á é í ó ú ü ñ` and their capitals, exactly the letters the fold knows, so two Tags never differ by a letter it does not reach; with digits, single spaces and single hyphens, 2 to 30 characters, beginning and ending with a letter or a digit, and never a hyphen beside a space.
    Anything else, `#` included, is refused; "la floresta" and "la-floresta" are two Tags, and merging is the tool.
  - **`/problemas` is the address of the list of Problems, narrowed or not**: `/problemas?categoria=<slug>` and `/problemas?etiqueta=<tag>`, one of each at most, combined with each other and with the order by **Votes**; the API's list takes `category` and `tag` alike.
    With neither, `/problemas` is the list of every Problem, which was at `/` until 2026-12-21; `/` is the home page, which shows the six most voted **Problems** and the six most voted **Solutions**, and sends an old address of the list, with its order or its page, on to `/problemas` ([spec #402](https://github.com/redplanettribe/problem_repo/issues/402)).
    A Tag in the address matches in any spelling, and one no Problem that can be seen carries answers `404`, as an unknown Category does.
- Amended 2026-12-17, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333), which built the list of every **Solution** this record names, as it was until 2026-12-21; the amendment of that day below says what it is now:
  - `GET /api/v1/solutions` lists every **Solution** anyone sees, newest first, paged as the list of **Problems** is; with `category=<slug>` it holds those that **address** at least one **Problem** anyone sees filed under that **Category**, each once however many of its **Problems** are.
    The narrowing reads the **Problems'** **Categories** at the time of the request, so a **Solution** stores no **Category** of its own, and its poster has nothing to choose and nothing to keep up to date when a **Problem's** poster edits its **Categories**.
  - A **Solution** whose only **Problem** under that **Category** is **Hidden** or **Removed** leaves its list, as do one whose **Problems** are filed under no **Category** and one that addresses no **Problem** anyone sees; each is still in the full list.
    A **Hidden** **Solution** is listed for nobody, its poster included, so the list reads no session and answers the same to everyone.
  - The list takes one **Category** at most, no **Tag** and no order: a **Solution** has no **Votes** to order by, and narrowing by the **Tags** of its **Problems** was not asked for; it can be added later without undoing this.
    An unknown slug answers `404`, as it does for **Problems**.
  - `GET /api/v1/solutions/sitemap` answers which **Categories** hold at least one **Solution**, in the list's order, for the site's sitemap to list a **Category's** list of **Solutions** only while it is not empty, as it does a **Category's** list of **Problems**.
  - Renaming a **Category** rewrites nothing of a **Solution**: its searched words hold no **Category**, and the list narrows by the slug, which never changes.
    No longer so since 2026-12-21: the words hold its own **Categories'** names, and a rename rewrites them ([ADR 0023](0023-search-folds-text-itself-and-every-database-runs-the-c-locale.md)).
- Superseded in part 2026-12-20 by [ADR 0027](0027-solutions-carry-their-own-categories-tags-and-votes.md), and built 2026-12-21 by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): a **Solution** carries **Categories** and **Tags** of its own, so "Solutions carry neither" above and the amendment of 2026-12-17 no longer describe the site, and what the rest of this record says of a **Problem's** **Categories** and **Tags** holds for a **Solution's**:
  - The **Tags** are one pool: the row of one goes with the last post of either kind that carries it, **Hidden** ones counted, and refusing or merging it acts on both kinds.
    A **Category** is not deleted while a post of either kind is filed under it.
  - **`/soluciones` is the address of the list of Solutions, narrowed or not**, with the parameters of `/problemas`: it narrows by the **Solution's** own **Category**, **Tag** or both, and is ordered by newest or by **Votes**.
    One whose **Problems** are all **Hidden** or **Removed** keeps its place in it, and a **Tag** no **Solution** anyone sees carries answers `404`.
    The API's list takes `category`, `tag` and `order`, and reads the session only to say whether the **Member** asking holds a **Vote** on each.
