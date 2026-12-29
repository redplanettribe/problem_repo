# A Mention points at the Member, and leaving the site takes the name out of other Members' Comments

A **Mention** is written as `@` and a **Username** in the text of a **Comment**, and is saved as a reference to the **Member**, not as the name.
It shows the **Username** the **Member** has now, spelled their way, and links to their **Public page**: `@pena` reads `@Peña`.
When that **Member** leaves the site, the reference is cleared in the leave's transaction and the **Comment** reads "alguien que dejó el sitio" in its place, with no `@` and no link, as a post they left behind does.

[ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) promises that leaving erases a **Member** at once, and a **Username** left in another **Member's** text can still identify the person, as the research in [issue #461](https://github.com/redplanettribe/problem_repo/issues/461) found.
The design is resolved in [issue #467](https://github.com/redplanettribe/problem_repo/issues/467).

## Considered Options

- **Text only, with the link worked out on each read**: nothing to store and the text stays exactly as typed, but the retired **Username** stays readable in other people's **Comments**, and a rename breaks the link.
- **Text, with a reference kept only to tell the Member**: survives a rename for the **Notification**, but leaves the same name behind.
- **Text, rewritten in every Comment when a Member leaves or is renamed**: ends in the same place, but has to find the name again in text it did not mark, and changes other **Members'** words by a search.
- **Refusing a Comment that names nobody**: catches a mistyped name, but people write `@` for accounts on other sites too.
- **A switch to refuse being mentioned**: the law allows it and does not require it; it stops nobody from typing the name, and leaves it as plain text that outlives the **Member** leaving.

## Consequences

- Text saved without references cannot be turned into them reliably later, since a name may have been retired or renamed by then, so this is hard to reverse.
- The stored text is not exactly what was typed: it marks where each **Mention** stands, and which **Member** it points at is kept beside it, so clearing that is enough and no text is rewritten.
  What stays says that somebody was mentioned there, never who.
- A name is compared on the folded form of [ADR 0013](0013-usernames-are-unique-on-a-folded-form-and-never-reused.md), and the whole name must match: `@anamaria` never mentions `ana`.
  The `@` does not count straight after a letter, a digit or `_`, nor inside a web address, and punctuation after the name is left out.
- A name that matches no **Member**, a retired one included, is saved as plain text with no warning, and stays so if someone picks it later.
- Names are resolved when a **Comment** is saved, and again on every edit.
  The edit form shows each **Mention** as `@` and the current **Username**, and "alguien que dejó el sitio" as ordinary text.
- Any **Member** can be mentioned: leaving out a **Blocked** one would show that they are Blocked, which [ADR 0021](0021-a-members-public-page-lives-at-their-folded-username-and-is-not-indexed.md) keeps off the site.
- A **Comment** mentions at most 5 different **Members** and is refused above that; the cap is a constant in code.
  A **Comment** that holds nothing but **Mentions** is refused as blank, so that a prefilled **Reply** sent untouched posts nothing.
- A **Username** typed without an `@`, or one that was plain text when saved, is not a reference: it stays after its **Member** leaves until someone asks the **Operator** to act.
- Applying a leave again after a restored backup clears its **Mentions** again.
- Amended 2026-12-28, by [issue #468](https://github.com/redplanettribe/problem_repo/issues/468): the time a **Mention** was made is kept beside its reference, so that one added by an edit is a new **Notification** ([ADR 0031](0031-notifications-are-read-from-what-is-there-and-seen-by-pressing-the-number.md)).
- Amended 2026-12-28, by [issue #470](https://github.com/redplanettribe/problem_repo/issues/470): a **Member** who has not yet accepted the consent version that names **Mentions** can be mentioned too.
  Their **Username** and **Public page** are already public; leaving the name as plain text would show who has not come back, and would outlive their leaving.
  They see no **Notification** until they accept, because the consent screen comes first ([ADR 0014](0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md)).
