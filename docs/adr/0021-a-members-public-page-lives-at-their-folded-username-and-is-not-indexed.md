# A Member's Public page lives at their folded Username and is not indexed

Each **Member** has a **Public page** listing the **Problems** and **Solutions** they posted, and its address is `/miembros/<folded Username>`, the lowercased, accent-free form [ADR 0013](0013-usernames-are-unique-on-a-folded-form-and-never-reused.md) already uses for uniqueness: `Anual` lives at `/miembros/anual`.
The page shows the Username exactly as typed, any other spelling of it answers a `308` to the folded address, and the page is `noindex, follow` and absent from the sitemap.
It exists only while its Member does: the address answers the same plain `404` as a Username nobody ever picked from the moment the Member leaves the site, and so does an old Username after the Operator renames the Member.
The design is resolved in [issue #163](https://github.com/redplanettribe/problem_repo/issues/163).

## Considered Options

- **The Username as typed in the address** (`/miembros/Peña`): faithful to the name, but a pasted link turns into `%C3%B1` in WhatsApp and email, where most links to the site travel, and every spelling needs a redirect either way.
- **Indexing the page and listing it in the sitemap**: more ways into the catalogue, but a page that groups one person's posts is the re-identification risk [ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) names, and a search engine's cached copy outlives the Member leaving; the post pages are what should be found.
- **A page that says the Member left, or a `410`**: tells a visitor why the link died, but confirms that a person was there and left, and needs something kept to tell the cases apart.
- **Redirecting a renamed Username to the new one**: keeps old links alive, but the Operator renames a Username because it is offensive or impersonates someone, so the old name should stop working.
- **`404` for a Member with nothing visible**: avoids empty pages, but makes the page's existence depend on its contents and hides a poster's own **Hidden** posts from them.

## Consequences

- The address folds ñ to n, the cost ADR 0013 describes: `Peña` lives at `/miembros/pena`, and only the page itself spells the name properly.
- Changing the address form later breaks every shared link or needs a redirect for each Member, so it is hard to reverse.
- `/miembros/<folded Username>` lists the Member's Problems and `/miembros/<folded Username>/soluciones` their Solutions, each newest first with the paging of the list of **Problems**, and each links to the other with its count.
- `/miembros` on its own answers `404`: there is no directory of Members, and `miembros` joins the reserved Usernames.
- A Member with nothing visible still has a page, with an empty state; it reveals only that the Username is taken, which picking a Username already reveals.
- The page shows nothing about the Member beyond the Username and their **Avatar**: no join date, no **Votes**, no mark that a **Login** is **Blocked**.
- The Avatar was added by [issue #161](https://github.com/redplanettribe/problem_repo/issues/161) and follows the page: it is erased at once when the Member leaves the site, and it is shown here and on the private `/perfil` only, not beside the Username on a post.
  The page still carries no report form, so a bad Avatar is reported to the Operator by email, as a bad Username is.
  Amended 2026-12-18: the site header also shows the logged-in Member their own Avatar, as the control of their Member menu ([spec #383](https://github.com/redplanettribe/problem_repo/issues/383)); it is still never shown beside a Username on a post, a card or a search row.
  Amended 2026-12-28, by [spec #480](https://github.com/redplanettribe/problem_repo/issues/480): it is also shown beside the Username on each of the Member's **Comments**, so that a reader sees who is talking; a post, a card and a search row still show none.
- A Username shown on a Problem or a Solution links to the Public page everywhere; "alguien que dejó el sitio" is plain text.
- Amended 2026-12-28, by [issue #465](https://github.com/redplanettribe/problem_repo/issues/465): the Public page lists no **Comments**, since a public list of one person's **Comments** enlarges the grouping this record keeps out of search engines.
  A Member finds their own on a private list at `/perfil/comentarios`, `noindex` and seen only by them, which is how they remove what they want gone before leaving the site; a **Comment** under a **Hidden** post is listed with its own text and no title or link to the post.
  Amended 2026-12-29, by [issue #480](https://github.com/redplanettribe/problem_repo/issues/480): the title and the link stay for the Member who posted that post, since they still see it.
