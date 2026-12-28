# Notifications are read from what is there, and seen by pressing the number

A **Member** learns on the site that they were answered or mentioned, or that a **Solution** addresses their **Problem**, from a **Notification**.
No **Notification** is stored: the list is read each time from the **Comments**, the **Mentions** and what **Solutions** address, and each **Member** has one stored date, when they last marked them as seen.
Whatever is later than that date is new.
The number of new ones, in the header, is the button of a form: pressing it sends a POST to the Rust API that moves the date to now, and redirects to the list at `/perfil/notificaciones`.

A stored record of who answered or mentioned whom would be a new kind of personal data, as the research in [issue #461](https://github.com/redplanettribe/problem_repo/issues/461) found, and would have to be kept true each time something is Hidden, shown again or Removed, or a **Member** leaves.
The design is resolved in [issue #468](https://github.com/redplanettribe/problem_repo/issues/468).

## Considered Options

- **A row for each Notification**: lets a **Member** mark or dismiss one alone, but needs an expiry, a cleanup for every way its **Comment** can go, and a write for each **Member** told.
- **Opening the list marks it as seen**: what people expect, but a page load would write, so a browser or a link that loads the page ahead of time would clear the number unseen; [ADR 0001](0001-nextjs-as-thin-ssr-frontend.md) keeps pages to rendering.
- **Only a "Marcar como vistas" button on the list**: writes cleanly, at the cost of one more press every time.
- **A switch to turn them off**: the law allows it and does not require it; nothing is sent and nobody is interrupted, so ignoring the number is enough.

## Consequences

- One **Notification** cannot be marked as seen or dismissed alone, and following one to its **Comment** marks nothing.
- The number cannot be opened in a new tab, and going to the list by its address does not clear it; the list then marks what is new and offers "Marcar como vistas".
  After the redirect the list still marks as new what was new before the press, so the redirect carries the earlier date.
- A **Notification** exists only while its **Member** can read what it points to.
  Hiding or removing takes it away with no trace, and showing again brings it back under its first date, so it may not count as new.
  Under a **Hidden** post, only the **Member** who posted it keeps theirs.
- What a **Solution** addresses is announced without who said it, which the site shows to nobody.
- A **Mention** needs the time it was made stored beside its reference ([ADR 0030](0030-a-mention-points-at-the-member-and-goes-when-they-leave.md)), since an edit can add one long after the **Comment** was written.
  An edit that keeps a **Mention** keeps its time.
- The date starts at the release for a **Member** who exists by then, and at joining for everyone after, so nothing older counts as new.
- Leaving the site erases the date with the **Member**.
- The count runs on every page a **Member** loads, so the specs must give each of its sources an index, and it stops counting at 100, shown as "99+".
- Telling **Members** by email later would need a record of what was sent, which this does not have.
