# Posting limits are counted from the posts and have no per-client cap

The site opens for posting with no CAPTCHA and no moderators, so a script could fill the list faster than a maintainer can hide posts from the command line.
So posting a **Problem** or a **Solution** is capped per **Member** and across the whole site, and the caps are counted in Postgres from the rows of the posts themselves, as [ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md) counts sent **Login codes**.
The caps bound a flood to what a maintainer can clean by hand; they do not keep spam out, which is the work of reports and blocking.
The design is resolved in [issue #156](https://github.com/redplanettribe/problem_repo/issues/156).

## Considered Options

- **A cap per client, as login has**: posting needs a session, so the Member is the natural unit, and many people share one address behind a mobile carrier or a community centre, so a client cap would stop the people the site is for.
  Someone holding many Members is bounded by the site-wide cap and by the login caps of ADR 0015.
- **A site-wide cap that only alerts**: keeps posting open through a busy day, but a site with no moderators has nobody to act on the alert in time, so it closes posting instead.
- **A separate table of posting events**: survives any delete, but duplicates what the posts' rows already record.
- **Remembering who a departed Member was, so that leaving does not reset their count**: closes the leave-and-return loop, but keeps a link [ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) erases at once.
  The loop is bounded by the first-day cap, the 10 codes a day per address and the site-wide cap, and deliberate abuse is answered by blocking the **Login**.
- **A reputation that loosens the caps over time**: more to build and explain than one tighter cap for a Member's first day.
- **Fuzzy matching of duplicates**: two Members posting the same Problem is legitimate, and showing similar Problems belongs with keyword search.

## Consequences

- A Member may post 1 Problem a minute and 5 a day, or 2 a day during the 24 hours after they consented; Solutions have the same caps, counted apart from Problems.
- The whole site accepts 60 Problems an hour and 200 a day, and the same again for Solutions.
  Reaching a site-wide cap closes that kind of posting for everyone until the window rolls over, while reading and **Votes** stay open.
- The windows are rolling and the limits are constants in code, not environment variables, as in ADR 0015.
  Nobody is exempt: the site has no roles, and a maintainer who loads many Problems does it from the command line.
- A post counts once it is stored, and keeps counting if its Member removes it or a maintainer hides it, so removing a post must leave something to count.
  A post refused by validation, by a cap or as a duplicate does not count, and edits are not capped by this decision.
- A Problem with the same title and description, as stored, as one the same Member posted and that is still on the site is refused, with a link to the one already there.
  The duplicate check runs before the caps, and a repeat within 10 minutes is answered as a success that leads to the Problem already there, so a double click meets neither the refusal nor the cap of one a minute.
  Whether a repository address may be posted twice is a rule about what a Solution is, decided with it.
- The count and the insert run in one transaction serialised per Member, so a Member never exceeds their own cap; the site-wide cap may overshoot by the few posts that different Members land in the same instant.
- The post that fills a site-wide cap logs a warning and emails the **Operator**, by the route a report takes, so the email needs no record of having been sent; if it fails the post still stands.
- The form page checks the caps when it is requested and shows the message in place of the form, so nobody writes a Problem they cannot post; the check on the `POST` stays as the backstop and answers `303` like every other form ([ADR 0001](0001-nextjs-as-thin-ssr-frontend.md)).
  A cap can then only be met with a text in hand when it filled while the Member was writing, which is rare enough that the browser's Back is the way to recover the text, and no draft is stored.
  Amended 2026-12-22, by [issue #380](https://github.com/redplanettribe/problem_repo/issues/380): no draft is stored on the server, but the browser keeps one.
  A refusal by a rule, such as no **Category** chosen, is common, the form came back empty, and Back does not recover the text in every browser: Firefox returned an empty form.
  So a small Client Component keeps what is typed in the four forms that post or edit a **Problem** or a **Solution** in the tab's `sessionStorage`, which is never sent anywhere and goes with the tab.
  A draft belongs to one **Member** and one form; it is cleared once the post or the edit is stored, on "Cancelar", on "Salir" and on leaving the site.
  A form that posts opens with its draft; one that edits does so only after a refusal, so that an old draft never hides the text as stored.
  A cap or a block that takes the form's place leaves the draft for when the form is back.
  Without JavaScript, or without room in `sessionStorage`, the forms work as before, and the page says that a step Back may recover the text, not that it will.
  Wherever this record says below that Back recovers a text, the draft now does so first.
  When a site-wide cap and a Member's cap are both reached, the site-wide one is answered, since waiting the other out would not help.
  Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333): for a **Solution** the caps are checked once its **Repository** is known, at the end of the first of its two steps, still before anything is written, and the block that asks for the address stays open while only a posting cap is reached, since the **Repository** may be a **Solution** already, which no posting cap refuses.
  Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): the pages that start from the **Repository** and not from a **Problem** are told of a posting cap before the address is given, and close on it, since posting a **Solution** is all they are for; saying that one addresses another **Problem** stays open on that **Solution's** page.
  The form that starts from the **Repository** searches the **Problems** by sending itself as a `GET` to its own page, so what the **Member** typed is in the query string, and a refusal that leads back to a **Solution's** form, that one, the one on a **Problem's** page or the edit, carries it there too; when the address would pass 28 KiB, the longest texts are left out, no more of them than needed, and Back recovers them: still no draft is stored on the server, and the request logs of Node and of the API leave query strings out.
  Two descriptions of 5,000 characters each, in Spanish with accents and line breaks, take about 20 KiB and fit.
  Node takes headers of up to 64 KiB, set in the `Dockerfile` for production and the dev stack alike, which hold that address, the `Referer` that may repeat the one before it, and the cookies.
  The search and the other buttons that send the form as a `GET` are held to those 64 KiB alone: past them, as with thousands of emoji in both descriptions, Node answers a bare `431`, and Back recovers the text.
  The proxy in front of production documents a limit of 16 KB on an address, but passed ones of 48,000 bytes on to the site on 2026-12-21; if it ever holds to it, long forms are refused there.
  A cap met on the post leads to the first step without the text, where the browser's Back recovers it as above.
  Amended 2026-12-28, by [spec #480](https://github.com/redplanettribe/problem_repo/issues/480): a refused **Report** about a **Comment** goes back to its form the same way, with the reason, the text and the reply address; the one about a **Post** still comes back empty.
  A refused **Comment** or **Reply** goes back that way too, with its text, to the form it was sent from, whatever refused it, a cap included.
  Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): a **Solution** may be posted with the new **Problem** it addresses, both or neither, and each counts toward the caps of its own kind, so a cap reached on either kind, the **Member's** or the site-wide one, refuses both and spends neither.
  The numbers are those above, and the statement that the one addresses the other is not counted, as for any posted **Solution**.
  A cap on **Problems** leads back to the form with what was typed, since the **Solution** may still be posted for a **Problem** on the site.
  The form says that cap when the **Member** opens the fields of a new **Problem**, in place of them, or above them once something is typed there.
  A **Problem** the same **Member** already posted refuses both however recent it is, and is named as the one to address; the same form sent again within 10 minutes is a repeat, known by its **Repository** and its **Problem** together.
- The site shows, in Spanish, with the wait rounded up, in minutes under an hour and in hours otherwise, and with "soluciones" in place of "problemas" for a Solution:
  - "Ya publicaste varios problemas hoy. Podrás publicar otro en N horas." for the daily cap;
  - "En tu primer día puedes publicar 2 problemas. Podrás publicar otro en N horas." for the first-day cap;
  - "Acabas de publicar. Espera un minuto antes de publicar otro." for the cap of one a minute;
  - "En este momento no se pueden publicar problemas. Inténtalo más tarde." for a site-wide cap;
  - "Ya publicaste este problema." for a duplicate.
- Reports and images take the same mechanism with their own numbers, each decided with its feature; **Votes** take none.
  Amended 2026-12-12: this line first said that **Votes** took the mechanism too, with their own numbers, but when they were decided ([issue #158](https://github.com/redplanettribe/problem_repo/issues/158)) they took no limit at all, per **Member**, per client or across the site, and [spec #237](https://github.com/redplanettribe/problem_repo/issues/237) built them so; the line is amended so that it no longer reads as a promise of caps on **Votes**.
  One **Vote** per **Member** on each **Problem**, and on each **Solution** since [spec #402](https://github.com/redplanettribe/problem_repo/issues/402), bounds them, and the login caps of [ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md) throttle creating **Members**; a cap is revisited only if counts are gamed.
  Amended 2026-12-28, by [issue #466](https://github.com/redplanettribe/problem_repo/issues/466): **Votes** on **Comments** take no limit either, although they order the thread by default, since a cap per **Member** would not stop one person who votes with several **Members**.
- Amended 2026-12-14, by [spec #281](https://github.com/redplanettribe/problem_repo/issues/281): **Images** and **Avatars** take the mechanism with their own numbers ([ADR 0024](0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), but they are counted from an upload log, `picture_uploads`, not from the pictures themselves, which this record rejected as "a separate table of posting events" for posts.
  A deleted **Image** loses its row at once and a replaced **Avatar** its key, so there is nothing of them left to count, and an upload and a delete in a loop would never meet a cap.
  A row of the log holds the kind, the **Member** and the time and nothing of what was uploaded; it is written in the transaction that adds the **Image** or sets the **Avatar**, where the cap is judged, so a refused file is never counted.
  The hourly cleanup deletes the rows older than a day, the longest window a cap looks back, and a **Member** who leaves keeps counting toward the site-wide caps as nobody.
  An upload filling a site-wide cap closes uploading for everyone and nothing else, and emails the **Operator** once, "El sitio llegó a su límite de fotos", as a post does.
- Amended 2026-12-14, by [spec #311](https://github.com/redplanettribe/problem_repo/issues/311): a **Member** may create 20 **Tags** a day that nobody has used before, in a rolling 24 hours, with no first-day number and no site-wide cap ([ADR 0026](0026-maintainers-define-categories-and-members-create-tags.md)); reusing a Tag that exists, or typing one a maintainer merged into another, is free, even when no **Problem** carries the Tag it was merged into and so it has no row yet.
  They are counted from a log, `tag_creations`, as uploads are, and not from the Tags themselves: a Tag's row is deleted when its last **Problem** goes, so a Tag created and taken off again, or whose Problem was removed, would leave nothing to count, and an edit, which this record leaves uncapped, would be a way to flood the site with words.
  A row of the log holds the Member and the time and never the Tag; it is written in the transaction that posts or edits, where the cap is judged, so a form that would pass the cap is refused whole and creates nothing.
  The hourly cleanup deletes the rows older than a day, and a Member who leaves takes their rows with them.
  Of two Members who type the same new Tag at once, one creates it and the other reuses it, and only the first is counted.
  Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): a **Solution** carries **Tags** of its own from the same pool ([ADR 0027](0027-solutions-carry-their-own-categories-tags-and-votes.md)), so the one log and its 20 a day count the Tags created on both kinds of post together, and a Tag's row goes with the last post of either kind that carries it.
  A **Solution** posted with a new **Problem** carries the same Tags as it, and each new one is created, and counted, once.
- Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333): a **Member** may say that a **Solution** already on the site addresses another **Problem** once a minute and 10 times a day, or 5 during their first day.
  There is no site-wide cap, so nothing about it closes the site or emails the **Operator**.
  The statement stored by posting a **Solution** is not counted, since the post itself is.
  They are counted from a log, `address_statements`, as uploads and new **Tags** are, and not from the statements: the Member who made one can undo it, which deletes its row, so a loop of saying and undoing would never meet the cap.
  A row of the log holds the Member and the time, and neither the **Solution** nor the **Problem**; it is written in the transaction that stores the statement, where the cap is judged, so a refused one is never counted and an undone one still is.
  The hourly cleanup deletes the rows a day old, and a Member who leaves takes theirs with them.
  Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402): a statement made on the **Solution's** page is the same statement, so one log counts both; the block there closes while the cap is reached, since saying it is all the block is for.
  The checks of **Repositories** have a cap of their own, 20 a day, decided in [ADR 0025](0025-posting-a-solution-asks-the-repositorys-host-and-is-refused-when-it-cannot-answer.md).
- Amended 2026-12-28, by [issue #469](https://github.com/redplanettribe/problem_repo/issues/469): writing a **Comment** takes the mechanism with its own numbers, a **Reply** counting as any other **Comment**, and under a **Problem** or a **Solution** alike.
  A **Member** may write 2 a minute and 50 a day, or 10 a day during the 24 hours after they consented; the whole site accepts 200 an hour and 600 a day.
  They are counted from the **Comments** themselves and from the records removed ones leave ([ADR 0022](0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)), so one that is **Hidden** or **Removed** keeps counting; edits are not capped.
  Filling a site-wide cap closes writing **Comments** for everyone and nothing else, and emails the **Operator** once, as a post does.
  - The same text by the same **Member** in the same place, directly under one **Post** or under one **Comment**, is refused with a link to the one there; within 10 minutes it is a repeat, answered as a success that leads to it.
    The same text in another place is not refused: "Gracias" to two people is legitimate, and pasting across **Posts** is for the caps and **Reports**.
  - The page of a **Post** checks the daily, first-day and site-wide caps when it is requested, and shows the message in place of the form at its end, with no "Responder".
    Amended 2026-12-29, by [issue #501](https://github.com/redplanettribe/problem_repo/issues/501): the message stands in the place of each "Responder" too, as [spec #480](https://github.com/redplanettribe/problem_repo/issues/480) says, so a **Member** reads why where they meant to answer.
    The cap of 2 a minute is judged only on the `POST`: a **Member** who has just written two **Comments** would otherwise land on a page that tells them to wait and keeps saying so until it is reloaded.
  - Links are not limited, for a new **Member** or any other: most spam needs only one, refusing them all would stop a newcomer who points to a useful **Solution**, and every link already carries `nofollow ugc`.
  - The site shows, in Spanish, with the wait rounded up as above:
    - "Ya escribiste muchos comentarios hoy. Podrás escribir otro en N horas." for the daily cap;
    - "En tu primer día puedes escribir 10 comentarios. Podrás escribir otro en N horas." for the first-day cap;
    - "Acabas de escribir varios comentarios. Espera un minuto antes de enviar otro." for the cap of 2 a minute;
    - "En este momento no se pueden escribir comentarios. Inténtalo más tarde." for a site-wide cap;
    - "Ya escribiste este comentario." for a duplicate.
  - **Reports** on **Comments** share the caps of **Reports** on posts, per client and site-wide, since what they protect is one mailbox.
