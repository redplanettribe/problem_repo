# Usernames are unique on a folded form and never reused

A **Member**'s **Username** is a label on an internal id, not the Member's identity: attribution and the login method point at the id.
A Username may use the Spanish alphabet (`a-z`, `á é í ó ú ü ñ`), digits and `_`, from 3 to 20 characters, starting with a letter, with no `_` at either end, and is shown exactly as typed.
Uniqueness is checked on a folded form, lowercased with accents removed and ñ read as n, so `José` and `jose` are one Username, and so are `Peña` and `pena`.
A Username once used is never given to another Member, even after a rename.
The site is in Spanish for people in Quito: an ASCII-only rule would mangle their names (stripping the ñ from `año` gives `ano`), while names that differ only in an accent or a capital would let one Member pass for another.

## Considered Options

- **ASCII only**: simplest to store and compare, but forces people to misspell their own names.
- **Unicode letters, compared as typed**: `José` and `Jose` would be two Members who look the same on the page.
- **Keeping ñ distinct from n when comparing**: kinder to `Peña`, but leaves `peña` and `pena` as two Members who are easy to confuse; folding blocks a lookalike at the cost of the second person picking another name.
- **Freeing a Username after a rename, at once or after a delay**: whoever takes it inherits the trust built under it, and any link to it now points at someone else.

## Consequences

- Changing the folding rule once Usernames exist means finding and resolving the Members who collide under the new rule, so it is hard to reverse.
- Changing only the capitals or accents of a Username keeps the same folded form, so it is not a rename.
- Members cannot rename themselves in v1; the Operator can, and the old Username stays reserved forever.
  The rename is built with the posting specs, where a Username first becomes visible to others; until then nobody but the Member sees it.
- Reserved names (the site's own words and routes) match the folded form exactly; offensive words match anywhere inside it. Both are short curated lists in code, and impersonation of real people is handled when reported, not detected.
