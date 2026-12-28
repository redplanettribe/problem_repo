# A block follows the Login and outlives leaving the site

Posting may not open without a way to stop a **Member**, and [ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) erases every **Login** the moment a Member leaves, so a block recorded only on the Member would cost one minute to undo: leave, and come back as someone new.
So a block is recorded against the **Login**, and when a **Blocked** Member leaves, a keyed hash of each of their Logins moves to a list that outlives them; a new Member who arrives through a listed Login starts Blocked.
Every block carries a review date and lapses on it unless a maintainer renews it, because a block with no end and no review is what Ecuador's data protection law rules out.

## Considered Options

- **Letting a block end when the Member leaves**: keeps ADR 0017 untouched, but the block stops nobody who knows the "Dejar el sitio" button.
- **Refusing to let a Blocked Member leave**: needs no list, but withdrawing consent must stay as easy as giving it ([ADR 0014](0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md)).
- **Refusing Login codes or login to a Blocked Login**: a Blocked Member could then not reach "Dejar el sitio", and the refusal would tell whoever holds a mailbox that its address was blocked.
- **Keeping the departed Login's address in the clear**: simplest to look up and to unblock, but the list would hold readable email addresses of people the site promised to erase.
- **A plain hash of the address**: needs no secret, but email addresses can be guessed and checked against it.

## Consequences

- This amends ADR 0017: one more thing outlives a Member who leaves, and only when they were Blocked: an HMAC-SHA-256 of each Login's issuer and subject, with the block's reason category and review date, and no Member id, **Username** or date of leaving.
  The **Privacy notice** says so, and names the basis and the period.
- While the person is a Member the block sits on their Login row in the clear, since the address is there anyway; the hash is written in the transaction that erases them.
- The key is a secret environment variable of its own.
  Losing it voids the list of departed Blocked Logins, which is accepted; rotating it means the same.
- A Blocked Member can log in, read, see their profile, remove what they posted and leave the site; posting, a **Vote** and an edit are refused with a message that says they are blocked and how to write to the **Operator**.
  Removing stays open because it only takes content off the site, and refusing it would turn every erasure into a request to the **Operator**.
  Someone who returns through a listed Login picks a Username and consents like anyone else, and learns of the block on their first write.
- A block lasts 1 year unless the maintainer gives another date, and blocking again renews it.
  The hourly cleanup task of [ADR 0011](0011-sessions-live-in-a-postgres-table-we-own.md) lifts a block and deletes a listed hash once its review date has passed.
- A maintainer blocks by **Username**, which blocks every Login that Member has (one, in v1), and can hide everything they posted in the same transaction.
  Unblocking is by Username while they are a Member, and by email address, hashed with the key, once they have left.
- A block targets a Login, never a person: someone Blocked who logs in with a different email address is a different Login and is not Blocked.
  The login limits of [ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md) and the first-day posting cap are what slow that down.
- Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333): a Blocked Member is refused checking a **Repository**, posting or editing a **Solution** and saying that one addresses a **Problem**, and may still remove a **Solution** they posted and undo what they said one addresses, since both only take something off the site.
  Hiding everything they posted covers their **Solutions**, and leaves what they said about other people's.
- Amended 2026-12-28, by [issue #469](https://github.com/redplanettribe/problem_repo/issues/469): a Blocked Member is refused writing or editing a **Comment**, and may still remove their own.
  Hiding everything they posted, with `--hide-posts`, covers their **Comments** in the same transaction, and leaves the **Replies** other **Members** wrote under them.
- Amended 2026-12-28, by [issue #468](https://github.com/redplanettribe/problem_repo/issues/468): a Blocked Member has **Notifications** and marks them as seen like anyone else, since that is part of reading the site ([ADR 0031](0031-notifications-are-read-from-what-is-there-and-seen-by-pressing-the-number.md)).
