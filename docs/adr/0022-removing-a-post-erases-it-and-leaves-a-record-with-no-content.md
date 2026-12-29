# Removing a post erases it and leaves a record with no content

A **Member** can remove a **Problem** or a **Solution** they posted, and a maintainer can remove any post from the command line; either way the post is **Removed**: its text, its images and everything attached to it are really deleted, at once, and nothing brings it back.
A **Member** removing their own post is asking for erasure, and Ecuador's data protection law treats a row kept out of view as suspension, not elimination, so an unseen copy would need a basis and a line in the **Privacy notice** that nothing in the site's design uses.
What stays is a record with no content, because the post's number is never reused ([ADR 0018](0018-a-posts-address-is-a-number-with-a-decorative-slug.md)) and the posting caps are counted from what a Member posted, removed or not.
For the same reason an edit overwrites: no earlier version of a post is kept.

## Considered Options

- **Withdrawing from view and keeping the row**: allows an undo and leaves maintainers the text of a removed post, but it is what **Hidden** already is, and it keeps personal data the Member meant to erase.
- **Erasing after a grace period**: gives second thoughts a window, but every read must skip half-removed posts and the Privacy notice must explain the delay; a confirmation page is the guard instead.
- **Refusing removal once a Problem has Votes or Solutions**, or keeping it as posted by nobody: spares the community the loss, but the text is the poster's, and the refusal only moves the same removal to an email to the **Operator**.
- **Leaving no record at all**: the cleanest erasure, but a Member could post, remove and post again without ever meeting a cap.
- **Keeping earlier versions of an edited post**: shows what voters saw before an edit, but keeps exactly what a Member edited out, and no part of moderation reads it.

## Consequences

- The record holds the post's number, its kind, when it was posted, when it was removed and who posted it.
  The hourly cleanup task of [ADR 0011](0011-sessions-live-in-a-postgres-table-we-own.md) clears who posted it after 24 hours, the longest window a posting cap looks back; leaving the site clears it at once, as for any post ([ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md)).
- A removed Problem's **Votes** are deleted, and so is every statement that a Solution addresses it; the Solutions themselves stay, even one left addressing no Problem.
  A removed Solution takes with it every statement that it addresses a Problem, whoever made them, and the record does not hold its **Repository**, which anyone can post again as a new Solution.
- Images are deleted from the object store, after the removal's transaction, and stop answering on the next request.
  Amended 2026-12-14: this line first said the store's "public cache may outlive the deletion; the images spec bounds that", but the bucket is private and nothing is cached ([ADR 0024](0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md), [spec #281](https://github.com/redplanettribe/problem_repo/issues/281)): an **Image** is served only by the API, through its row, with `private, no-cache`, so the row deleted in the removal's transaction makes its address a `404` at once.
  An object whose delete fails is left to the hourly cleanup, which deletes it within the hour; the bucket has no backup for it to come back from.
- Only the Member a post is posted by can remove it, whatever Votes or Solutions it has gathered, on a confirmation page that counts what goes with it and says it cannot be undone.
  A post that is posted by nobody can be removed only by a maintainer, so a Member is told to remove what they want gone before leaving the site.
- A maintainer's removal, for a data request or plainly illegal content, leaves the same record plus the reason category, and counts toward the poster's caps the same way.
  Removing a Hidden post keeps the date and reason category of the hide and nothing else.
- An edit is marked with the date of the last one and nothing more.
  A report about what a post used to say cannot be checked against the site.
- A removed post answers the plain 404 of ADR 0018, like a number never assigned.
- Amended 2026-12-13, by [spec #249](https://github.com/redplanettribe/problem_repo/issues/249), for **Problems**:
  - The record is a row of its own, in `removed_posts`, keyed by the post's kind and number, and the post's own row is deleted in the same transaction, so no read has to skip an emptied post.
  - "After 24 hours" counts from when the post was posted, so the link to who posted it lasts exactly as long as a posting cap can read it; a post removed later than that is recorded with no poster at all.
  - A removed Problem's **Reports** are deleted with it, since their text may quote what was erased; the Operator keeps the email each Report sent.
  - A restored database backup brings back what was removed after it was taken, so the removals are listed before the restore and applied again after it, as leaves are ([ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md)); applying them again also keeps their numbers taken.
- Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333), for **Solutions**, which are removed as the amendment above says of **Problems**, with these differences:
  - The record is a row of `removed_posts` with the kind `solution`, since the two kinds are numbered apart.
    The statements that the **Solution** addresses a **Problem**, whoever made them, and its **Reports** go in the same transaction; the **Problems** stay.
  - The **Repository** is free at once, because only the **Solution's** row held it.
    So removing a **Solution** does not keep its **Repository** off the site, and leaving it **Hidden** does.
  - A maintainer can also delete one statement and leave both posts, with `backend solution stop-addressing`, whoever made it and even the last one, which a **Member** cannot undo.
    It leaves no record but its log line.
  - The removals of **Solutions** are a list of their own around a restore, and each of its lines starts with the word `solution`.
    With one format for both, a list handed to the wrong command would erase posts nobody removed; the **Problems'** list keeps its format, so one saved by an older release still applies.
  - A statement undone or deleted since the backup comes back with it, since nothing records that it went; a maintainer deletes it again.
- Amended 2026-12-21, by [spec #402](https://github.com/redplanettribe/problem_repo/issues/402), for a **Solution's** own **Votes**, **Categories** and **Tags** ([ADR 0027](0027-solutions-carry-their-own-categories-tags-and-votes.md)): a removed **Solution's** **Votes** and its links to its **Categories** and **Tags** go in the same transaction as its statements and its **Reports**, and so does the row of each of its **Tags** that no other post, of either kind, carries.
- Amended 2026-12-28, by [issue #465](https://github.com/redplanettribe/problem_repo/issues/465), for **Comments**, which are removed as the amendments above say of **Posts**, with these differences:
  - Only the **Member** a **Comment** is posted by removes it, or a maintainer; the **Member** the **Post** is posted by cannot remove another **Member's** **Comment**, since that would be a moderator role.
    A **Blocked** **Member** may remove their own, and a **Member** may remove their own under a **Post** that is **Hidden**, where an edit is refused as any writing is: an erasure does not wait on what a maintainer decides about someone else's **Post**.
  - A removed **Comment** that has **Replies** leaves a placeholder in its place, "Comentario eliminado", so that the **Replies**, which are other **Members'** words, stay.
    The placeholder holds no text, no **Username**, no **Avatar** and no date, and carries no form of its own; **Members** can still write **Replies** under it, up to the cap of [ADR 0029](0029-a-reply-hangs-under-a-comment-and-a-comments-address-redirects-into-its-posts-page.md).
    It takes a place on its page of the thread, is not counted among the **Comments** the lists show, and goes in the transaction that removes its last **Reply**.
    A **Comment** with no **Replies**, and any **Reply**, leaves nothing on the page.
  - The **Comment's** **Votes** and **Reports** go in the removal's transaction, and its stored address answers the plain `404` even while the placeholder stands; each **Reply** under it keeps its own address.
  - The record holds the **Comment's** number, its **Post**, when it was posted, when it was removed and who posted it, the last cleared once the longest cap on commenting can no longer read it.
    A **Comment's** number comes from a sequence and would not be reused anyway; the record is kept for the caps and so that removals can be applied again after a restored backup.
  - The removal is confirmed on a page that says it cannot be undone and counts the **Replies** that stay and the **Votes** that go.
  - An edit overwrites, at any time, and is marked "editado" with the date of the last one; a **Reply** that arrived before the edit changes nothing and is marked in no way, so a reader has only the two dates to compare.
- Amended 2026-12-28, by [issue #469](https://github.com/redplanettribe/problem_repo/issues/469), for a **Comment** a maintainer hides or removes:
  - A maintainer's removal, with `backend comment remove`, does what its **Member's** does, placeholder included, and its record also holds the reason category; `--with-replies` removes the **Replies** too.
    Removing a **Hidden** **Comment** keeps the date and reason category of the hide and nothing else.
  - Who posted it is cleared from the record 24 hours after the **Comment** was written, the longest window a cap on commenting looks back ([ADR 0019](0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
    A **Comment** erased with its **Post** leaves the same record, so that it keeps counting too.
  - A **Hidden** **Comment** is seen only by the **Member** it is posted by, in its place and marked "Oculto"; they may remove it and not edit it.
    To everyone else, one with **Replies** in view is the line "Este comentario no está disponible", with no text, **Username**, **Avatar**, date or form, and one without leaves nothing; it is not counted in the lists, and its stored address answers the plain `404`.
  - Nobody writes a **Reply** under a **Hidden** **Comment** until it is shown again or removed, unlike under a removed one: it is under review, and its conversation waits with it.
  - Hiding leaves the **Replies**, which are other **Members'** words, unless the maintainer gives `--with-replies`; `unhide --with-replies` shows again only the **Replies** hidden together with the **Comment**, and never one hidden for its own reason.
  - The removals of **Comments** are a list of their own around a restore, `backend comment removals` and `backend comment reapply-removals`, and each of its lines starts with the word `comment`.
    It is applied after the leaves and before the removals of **Posts**, which would give the **Comments** still under them the date and reason of their own removal.
