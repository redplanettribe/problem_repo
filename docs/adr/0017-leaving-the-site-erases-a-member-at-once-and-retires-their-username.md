# Leaving the site erases a Member at once and retires their username

Withdrawing consent must be as easy as giving it ([ADR 0014](0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md)), so a **Member** leaves the site themselves, and leaving erases them at once, in one transaction, during the request.
The Member's Logins, username, consent record, every session on every device, and any **Pending login** and sent Login code rows for their address are deleted with a real `DELETE`, and so is the Member row itself.
Two things outlive them, neither linked to the person: the folded form of their username, kept in a list of retired usernames so that nobody else can take it, and what they posted, kept without their name.
Art. 15 LOPDP accepts either deleting data or making it permanently unrecognisable; deleting leaves nothing to argue about, and anonymised data is outside the law while its owner cannot be identified (art. 2 LOPDP).

## Considered Options

- **Marking the Member as leaving and erasing within the 10 working day deadline**: leaves room for second thoughts, but every query must handle a half-departed Member.
- **A login code to confirm**: guards against someone using an unlocked session on a shared computer, but makes leaving harder than logging in and spends a code against the login limits, while a malicious leave exposes no data.
- **A tombstone Member that keeps the id**: keeps a departed Member's posts grouped together, and grouped texts can identify the person again.
- **Deleting what the Member posted**: orphans the Solutions linked to their Problems; the catalogue belongs to the community.
- **Freeing the username after leaving**: lets someone pass for the Member who left, against the never-reused rule of the username ADR.
- **A keyed hash of the retired username**: unreadable in a database dump, but adds a secret to protect a string that was already public.

## Consequences

- "Dejar el sitio" sits on a private page reached from the username in the header (working route `/perfil`), which also shows the username, the login email and when the Member consented; the consent screen's "Dejar el sitio" leads to the same confirmation.
  Its look belongs to the screens of the login spec.
- Confirming is one page that says what is erased, that the username never returns, that what they posted stays without their name, and that coming back makes them someone new, with a "Sí, dejar el sitio" form POST under the session ADR's CSRF check.
- This refines ADR 0014, which says leaving erases the username: the folded form stays, with no id, no date and no link, and the Privacy notice says so ("conservamos tu nombre de usuario, sin ningún vínculo contigo, para que nadie más lo use").
  Retired usernames are checked like the curated reserved list, so a Member who comes back cannot pick their old one.
- The posting specs inherit an amended rule: a **Problem** (and a **Solution**) is posted by exactly one Member, or by nobody once that Member has left, shown as "alguien que dejó el sitio"; a Member who wants a post gone deletes it before leaving.
- A departing Member's **Votes** are deleted in the same transaction, so the counts drop: a Vote kept without its Member could never be withdrawn, and someone who came back as a new Member could vote a second time.
  Re-applying a leave after a backup restore deletes them again.
- A `departures` table records each leave in the same transaction, with `member_id` and `departed_at`.
  The hourly cleanup task clears `member_id` once it is older than the longest database backup retention plus a day (8 days, against Sevalla's daily dump kept 7 days), and deletes the row after 5 years.
  Restoring a backup is followed by re-applying the leave to every `member_id` still listed, so lengthening backup retention means lengthening that window.
  Amended 2026-12-13: the removals made since the backup are applied again after the leaves ([ADR 0022](0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)).
- The `departures` row is the record of a self-service leave that art. 15 RGLOPDP requires.
  The Operator's log of emailed requests keeps the date received, the right asked for, the date answered, the outcome and the Member's id, never the email address or the username.
- A Member who cannot log in asks by email, and the Operator runs `backend member leave --username <name>`, which calls the same use case as the button.
- Amended 2026-12-11: when the Member who leaves was **Blocked**, a keyed hash of each of their Logins also outlives them, so that the block does ([ADR 0020](0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)).
- Amended 2026-12-16, by [spec #333](https://github.com/redplanettribe/problem_repo/issues/333): the **Solutions** a Member posted stay, posted by nobody, as their **Problems** do.
  What they said a **Solution** addresses stays too, said by nobody, so only a maintainer can take it back; their checks of **Repositories** and their rows of the log of statements are deleted in the same transaction.
- Amended 2026-12-28, by [issue #465](https://github.com/redplanettribe/problem_repo/issues/465): a departing Member's **Comments** stay, posted by nobody, as their posts do, unless the Member ticks "Eliminar también mis comentarios" on the confirmation page.
  Ticked, every one of their **Comments** is removed in the leave's transaction, those under a **Hidden** post included, as [ADR 0022](0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md) removes a **Comment**.
  The reason posts are kept, that the catalogue belongs to the community, is weaker for a **Comment**, and a **Comment** kept without its name is the weaker anonymisation, since a **Reply** may name whoever wrote it; erasing them all by default would lose the **Comment** that says a **Solution** now exists.
  The `departures` row records the choice, so that re-applying a leave after a restore applies it again.
  A **Comment** left posted by nobody can be removed only by a maintainer, and the confirmation page says so beside the box.
- Amended 2026-12-28, by [issue #467](https://github.com/redplanettribe/problem_repo/issues/467): every **Mention** of a departing Member in other **Members'** **Comments** loses its reference in the same transaction and reads "alguien que dejó el sitio" ([ADR 0030](0030-a-mention-points-at-the-member-and-goes-when-they-leave.md)).
- Amended 2026-12-29, by [spec #480](https://github.com/redplanettribe/problem_repo/issues/480): the Operator's command takes `--remove-comments`, which does what the ticked box does, and the Operator's log of emailed requests also keeps whether the **Comments** were removed.
