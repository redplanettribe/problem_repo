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
- Hard to reverse once Members have tagged: dropping Tags would erase their work, and turning them into a curated list means judging every Tag in use.
