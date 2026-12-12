# A post's address is a number with a decorative slug

A **Problem** lives at `/problemas/123-no-hay-agua-en-el-barrio` and a **Solution** at `/soluciones/45-nombre`: a short public number, then a slug made from the current title.
Only the number identifies the post; the slug is there for the person reading the link and for search engines.
These addresses are shared by hand, mostly over WhatsApp, and indexed, so they must be readable and must survive a title edit: any address with the right number and a missing or outdated slug redirects permanently to the current one, with no history of old slugs to keep.

The number is a second identifier beside the UUID, which stays the primary key and the id used inside the API and in foreign keys.
**Problems** and **Solutions** each count from 1 on their own; a number is assigned at posting, never changes and is never reused, and gaps are allowed.

The slug is never stored.
The API derives it from the title each time and returns it with the post, so pages, canonical links and the sitemap cannot disagree: lowercased, accents removed and ñ read as n (the folding of [ADR 0013](0013-usernames-are-unique-on-a-folded-form-and-never-reused.md)), every run of anything that is not a letter or a digit turned into one hyphen, none at either end, cut at a word boundary to at most 60 characters.
A title that leaves nothing usable gives the bare number, `/problemas/123`, as the address.

The number is everything before the first hyphen.
The current address answers 200; the right number with any other slug, or none, answers a 308 to the current address; everything else answers the same 404, whether the segment has no number, the number was never assigned, or the post is hidden or removed.

## Considered Options

- **The UUID alone**: no new column and never changes, but 36 unreadable characters in every shared link.
- **A slug alone**: the most readable, but slugs must then be unique, and a title edit either breaks every shared link or needs a table of old slugs.
- **The UUID followed by a slug**: the same behaviour with no new column, at the cost of the 36 characters.
- **A 410 or a "this was hidden" page for a hidden or removed post**: tells a visitor that something was there, which a hidden post should not; Next.js sends a 410 only from a Route Handler, which [ADR 0001](0001-nextjs-as-thin-ssr-frontend.md) rules out, and search engines drop a 404 as well.

## Consequences

- The numbers can be guessed and show how many posts exist; both are harmless for a public catalogue, and a hidden post answers like one that never existed.
  Amended 2026-12-12: to everyone but the **Member** it is posted by; they, logged in, still read their hidden post at its address, with a notice that it was hidden and whom to write to, and it is `noindex` (spec #202, as **Hidden** in the glossary says); once they leave the site nobody reads it.
- Changing the scheme after the site opens means redirecting every address already shared and indexed, so it is hard to reverse.
  Changing only the slug rule is cheap: old slugs already redirect.
- Each page's canonical link is its current address, and the sitemap lists every visible post by it; a hidden or removed post leaves the sitemap at once.
- A hidden post that is shown again gets its address back.
- The `problems` table gains the number in an expand migration that numbers existing rows in order of creation ([ADR 0007](0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).
