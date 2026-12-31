# Maintainer notes

What maintainers need that contributors do not, kept out of [`CONTRIBUTING.md`](../CONTRIBUTING.md) on purpose.
The production setup, the deploy flow, rollbacks and the weekly checks are in the [README](../README.md#production-setup); the maintainer's agent setup is in [`docs/agents/`](agents/README.md).

## The domain

The site is served on `soluciones.redplanettribe.org`, a subdomain of the org's `redplanettribe.org`, whose apex keeps serving the org's own site (domain decision [#26](https://github.com/redplanettribe/problem_repo/issues/26)).
There is no `www` host, no apex involvement and no redirect rule.

### Ownership and recovery

- `redplanettribe.org` is registered in the org's existing Namecheap account; the zone's DNS is Namecheap's too, not Cloudflare's, since it mostly serves the org site and email outside this repository.
- Keep on: auto-renew, a backup payment method, and two-factor authentication on the account.
- Access is shared with @martinruizn, so a second org member can renew the domain and edit its DNS when the maintainer is unavailable.
  Keep that true whenever the account's owner, payment method or 2FA device changes, and share access with every new maintainer who should be able to recover it.
- If the domain lapses or its records are lost, renew it from the account (or the shared access), then restore the records below; nothing in the image or the Terraform needs to change, since the host lives in `infra/production/` and the `SITE_URL` env var.

### The records

Three records on the `redplanettribe.org` zone point the subdomain at Sevalla: the `_cf-custom-hostname.soluciones` TXT, the `_acme-challenge.soluciones` TXT and the `soluciones` A record.
Six more let Amazon SES send Login codes from `login.soluciones.redplanettribe.org` ([ADR 0016](adr/0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)): three `<token>._domainkey.login.soluciones` CNAMEs for DKIM, the `bounce.login.soluciones` MX and SPF TXT of the custom MAIL FROM, and the `_dmarc.login.soluciones` TXT.
They are added by hand, never through Terraform: the Namecheap provider needs API eligibility and an IP allowlist that GitHub-hosted runners cannot meet.

- Take the type, host and value of each from `terraform output dns_records` in `infra/production/`; `just bootstrap-wizard` prints them at its `dns-records` step.
- The MX record's value in the output starts with its priority, `10`, which Namecheap's form takes in a field of its own.
- Never use Namecheap's `OVERWRITE` mode on this zone: it would wipe the org's other records.
- Never add a `CAA` record that excludes `pki.goog`: Sevalla's certificates come from it, and renewal would fail.
- The weekly drift job compares the live records with that output, so a deleted `_acme-challenge` record shows up before a certificate renewal fails; the [README](../README.md#weekly-checks) says how to restore one.

### Non-canonical hosts

Once the custom domain is `ACTIVE` in Sevalla, it is made primary and the `*.sevalla.app` domain is disabled, in the dashboard or the API, as a one-time step (the wizard's `domain-primary` step); Terraform cannot express either.
Redo it if the application or its domain is ever recreated.

### Moving to another domain

Only if the product gets its own brand name: add the new host as a second Sevalla domain, point `SITE_URL` at it in `infra/production/`, and redirect the old host with a 301.

## Moderation

The site has no moderators: what a **Report** tells the **Operator** is acted on by a maintainer, from the command line of the production container, whose environment already has what each command needs.

| Command | What it does |
|---|---|
| `backend operator email-test` | Sends one test email to the **Operator**, [to prove the route](#proving-that-the-sites-email-reaches-the-operator) |
| `backend report list --since <date>` | Prints the stored **Reports** [received since a day](#reading-the-stored-reports) |
| `backend problem hide --number <n> --reason <reason> [--note <text>]` | [Hides a **Problem**](#hiding-a-problem) |
| `backend problem unhide --number <n>` | Shows a **Hidden** **Problem** again |
| `backend problem remove --number <n> --reason <reason>` | [Removes a **Problem**](#a-request-to-remove-a-problem), which erases it and cannot be taken back |
| `backend solution hide --number <n> --reason <reason> [--note <text>]` | [Hides a **Solution**](#hiding-a-solution) |
| `backend solution unhide --number <n>` | Shows a **Hidden** **Solution** again |
| `backend solution remove --number <n> --reason <reason>` | [Removes a **Solution**](#a-request-to-remove-a-solution), which erases it and cannot be taken back |
| `backend solution stop-addressing --number <n> --problem <n>` | [Takes one **Solution** off one **Problem**](#a-report-about-a-solution-on-the-wrong-problem), whoever said that it addresses it |
| `backend comment hide --number <n> --reason <reason> [--note <text>] [--with-replies]` | [Hides a **Comment**](#hiding-a-comment), and its **Replies** when asked |
| `backend comment unhide --number <n> [--with-replies]` | Shows a **Hidden** **Comment** again, and the **Replies** **Hidden** together with it when asked |
| `backend comment remove --number <n> --reason <reason> [--with-replies]` | [Removes a **Comment**](#a-request-to-remove-a-comment), and its **Replies** when asked; it cannot be taken back |
| `backend comment removals --since <date>`, `backend problem removals --since <date>`, `backend solution removals --since <date>` | Before [a database restore](#restoring-a-database-backup), prints what was **Removed** since a day: the **Comments**, the **Problems** and the **Solutions**, a list for each |
| `backend comment reapply-removals`, `backend problem reapply-removals`, `backend solution reapply-removals` | After it, reads its own list and removes what it names again |
| `backend image remove --key <key>` | [Erases one **Image**](#a-report-about-one-image), by the key its address shows, and leaves its **Problem** or its **Solution** as it was; it cannot be taken back |
| `backend image reconcile` | After [a database restore](#restoring-a-database-backup), drops every **Image** and clears every **Avatar** whose object the store no longer holds, and says how many, the **Images** of **Problems** and of **Solutions** also apart |
| `backend tag refuse --tag <tag>` | [Takes a **Tag** off every **Problem** and every **Solution**](#a-report-about-a-tag) and refuses it from then on |
| `backend tag allow --tag <tag>` | [Forgets a **Tag's** refusal](#allowing-a-refused-tag) |
| `backend tag merge --from <tag> --into <tag>` | [Merges one **Tag** into another](#merging-tags), and remembers it |
| `backend member block --username <name> --reason <reason> [--until <date>] [--hide-posts]` | [Blocks a **Member**](#blocking-a-member), and hides what they posted, their **Comments** included |
| `backend member leave --username <name> [--remove-comments]` | [Makes a **Member** who asked by email leave the site](#a-member-who-asks-by-email-to-leave-the-site), and removes all their **Comments** when they asked for it; it cannot be taken back |
| `backend member remove-votes --username <name>` | [Removes every **Vote** of a **Blocked** **Member**](#removing-a-blocked-members-votes), on **Problems**, on **Solutions** and on **Comments** |
| `backend member remove-avatar --username <name>` | [Removes a **Member's** **Avatar**](#a-bad-avatar) and deletes its object |
| `backend member unblock --username <name>` | Lifts a **Member's** block |
| `backend login unblock --email <address>` | Lifts the block of a **Login** [whose **Member** left the site](#when-a-blocked-member-leaves-the-site) |

A hide, a removal and a block each take a reason, one of the four a **Report** gives: `personal-data`, `spam`, `offensive-or-illegal` and `other`.
It is never a **Problem's** **Category**, which only its poster chooses and no command changes.

A **Report** of personal data is the one with a legal clock, from Ecuador's data protection law: hide the **Problem**, the **Solution** or the **Comment** within 3 working days, and answer the person within 10, at the reply address their **Report** gave or by replying to their email.
The **Posting rules**, at `/normas`, promise both to anyone who finds their data on the site.

A database backup restored later loses the hides and blocks made after it was taken, and undoes the unhides and unblocks; the sections below say what to run again, and the leaves and the removals are applied again as [the restore](#restoring-a-database-backup) describes.

### A request to remove a Problem

A **Member** removes a **Problem** they posted themselves, from its page; once they have left the site, nothing they posted is theirs to remove, and they ask the **Operator** by email.
A request to remove one, from them or from a person whose data it holds, or a **Problem** that is plainly illegal, is answered in two steps:

1. Hide it at once, with `backend problem hide` and the reason the request gives, so it is out of view within [the legal clock](#moderation) while the request is checked.
   Hiding can be undone; removing cannot.
2. Once the request holds, remove it, in the production container:

   ```sh
   backend problem remove --number <n> --reason <reason>
   ```

   The reason is one of the four a hide takes.
   It removes any **Problem**, **Hidden** or shown, **posted by** a **Member** or by nobody, by the same use case as the "Sí, eliminar" button ([ADR 0022](adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)).

The **Problem** is **Removed**: its row, with its title, description and **Place**, is deleted, and the **Comments** under it, its **Votes**, its **Reports**, its **Images** and its links to its **Categories** and **Tags** with it, in one transaction.
Each **Comment**, **Hidden** or shown and whoever posted it, leaves the record that [removing one](#a-request-to-remove-a-comment) leaves, with the same reason, and its **Votes** and its **Reports** go with it.
Every statement that a **Solution** addresses it is deleted too; the **Solutions** stay, even one left addressing no **Problem**.
The same transaction deletes the row of each of its **Tags** that no other **Problem** and no **Solution** carries, and the **Images'** objects are deleted from the store right after.
Read its **Reports** with `backend report list` first when they are still needed: afterwards only the emails they sent are left.
It cannot be taken back, and the command asks for no confirmation: check the number before pressing Enter.
What stays is a record with no content: the number, that it was a **Problem**, when it was posted, when it was removed, the reason given, and, when it was **Hidden**, the date and reason of the hide, never its note.
The record also names the **Member** it was posted by, so the removal still counts toward their posting caps, until 24 hours after it was posted; the hourly cleanup then clears that, leaving the site clears it at once, and a **Problem** posted longer ago than that is recorded with no poster at all.
The number is never given again, and its address answers the same `404` as a number never given ([ADR 0018](adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md)).

The command's log line is its output: the number, the reason and how many **Comments**, **Votes**, **Reports** and **Images** went with it, the **Reports** about those **Comments** counted and the **Votes** on them not, never the text.
It exits with a failure that says so when no **Problem** has the number, or when the **Problem** is already **Removed**, and then changes nothing; a number or a reason it cannot read is refused before it connects to the database.

A database backup restored later brings back the **Problems** removed after it was taken; [the restore](#restoring-a-database-backup) removes them again.

### A request to remove a Solution

A **Solution** is removed as [a **Problem**](#a-request-to-remove-a-problem) is, in the same two steps, hiding it first, with the same reasons, and it cannot be taken back either:

```sh
backend solution remove --number <n> --reason <reason>
```

It removes any **Solution**, **Hidden** or shown, **posted by** a **Member** or by nobody, with the **Comments** under it, as with a **Problem**, its **Votes**, every statement that it addresses a **Problem**, whoever made it, its **Reports**, its links to its **Categories** and **Tags**, the row of each **Tag** no other post carries, and its **Images**, whose objects are deleted from the store right after.
The **Problems** stay.
What stays of it is the record a **Problem** leaves, which does not hold its **Repository**: anyone can post that again at once, as a new **Solution** with a new number.
To keep a **Repository** off the site, leave its **Solution** **Hidden** instead.

The log line holds the number, the reason and how many **Comments**, **Votes**, statements, **Reports** and **Images** went with it, the **Reports** about those **Comments** counted and the **Votes** on them not, never the **Repository**, the name or the description.
The command refuses what `backend problem remove` refuses.
A database backup restored later brings back the **Solutions** removed after it was taken; [the restore](#restoring-a-database-backup) removes them again.

### A request to remove a Comment

A **Member** removes a **Comment** of theirs themselves, from its thread or from the private list of all of theirs, `/perfil/comentarios`, **Hidden** or not, and while they are **Blocked** too.
The list also reaches one under a **Hidden** **Post** somebody else posted, and opens without accepting a changed **Privacy notice**, where the thread does not.
Whoever posted the **Post** cannot remove other **Members'** **Comments** under it: they report them, as anyone does.
So the **Operator** is asked by a person whose data one holds, by a **Member** who cannot log in, or by one who has left the site, whose **Comments** stayed.

A **Comment**, a **Reply** included, is removed for the reasons [a **Problem**](#a-request-to-remove-a-problem) is, in the same two steps, [hiding it](#hiding-a-comment) first, and it cannot be taken back either:

```sh
backend comment remove --number <n> --reason <reason> [--with-replies]
```

The number is the last one in the **Comment's** address, `/problemas/<address>/comentarios/<n>` or the same under `/soluciones/`; **Comments** have one numbering for the whole site, so it says nothing of the **Post's**.
It removes any **Comment**, **Hidden** or shown, **posted by** a **Member** or by nobody, and under a **Hidden** **Post** too, with its text, its **Votes** and its **Reports**, in one transaction.

- **Without `--with-replies`** the **Replies** under it stay, since they are other **Members'** words.
  While one of them is in view, the thread says "Comentario eliminado" in its place, with no name and no date, and that line goes when the last **Reply** is removed.
- **With `--with-replies`** every **Reply** under it is removed too, for the same reason, and nothing stands in its place.
  Read them first: each may be by somebody else.
  It adds nothing for a **Reply**, which has none under it.

What stays of each one removed is a record with no text: the number, its **Post**, when it was written, when it was removed, the reason given, and, when it was **Hidden**, the date and reason of the hide.
The record names the **Member** it was posted by only when it was written less than 24 hours before, so that it still counts toward their caps on commenting; the hourly cleanup clears that 24 hours after it was written, and leaving the site clears it at once.

The log line holds the number, the reason, how many **Replies** and **Reports** went and whether the line stays in its place, never a text or a name.
The command exits with a failure that says so when no **Comment** has the number or it is already **Removed**, even while the line stands in its place, and then changes nothing; to remove a **Reply** left under that line, give the **Reply's** own number.
A number or a reason it cannot read is refused before it connects to the database.
A database backup restored later brings back the **Comments** removed after it was taken; [the restore](#restoring-a-database-backup) removes them again.

### A Report about a Solution

The email of a **Report** and `backend report list` say whether it is about a **Problem**, a **Solution** or a **Comment**, and the three are numbered apart, so check the kind before using the number.
Choose by what is wrong:

- **The Solution itself breaks the Posting rules**, in its name, its description or where its links lead: [hide it](#hiding-a-solution), which meets [the legal clock](#moderation), and [remove it](#a-request-to-remove-a-solution) when the data in it has to be erased.
- **The Solution is fine but does not address the Problem**: [take it off that Problem](#a-report-about-a-solution-on-the-wrong-problem) and leave both posts.
- **Its Repository is not open source**: [see below](#a-repository-that-is-not-open-source).
- **It is one of many by the same Member**: [block them](#blocking-a-member) with `--hide-posts`, which hides their **Solutions** and their **Comments** too.

### A Repository that is not open source

The site checks only that a **Repository** is public, and only when its **Solution** is proposed ([ADR 0025](adr/0025-posting-a-solution-asks-the-repositorys-host-and-is-refused-when-it-cannot-answer.md)).
The licence it shows is the host's guess at that moment, and none shown means only that the site learnt of none: Codeberg never reports one, and a licence GitHub or GitLab.com cannot name counts as none.
So a **Report** that a **Solution** is not open source is checked by hand:

1. Open the **Repository** and read its licence file and its README.
   No licence at all means nobody may reuse the code, however public it is.
2. When it is not open source, or the **Repository** is now private, gone or another project at the same address, hide the **Solution** with the reason `other` and a note that says what you found.
   Hiding rather than removing keeps the **Repository** from being posted again, and can be undone.
3. If its makers add a licence later, show it again with `backend solution unhide`.
   The licence the site shows stays the one stored when it was posted: nothing updates it, and the **Repository** cannot be edited.
   To correct it, the **Solution** has to be removed and posted again.

### A Report about a Solution on the wrong Problem

Any **Member** may say that a **Solution** addresses a **Problem**, and only they may undo it, so a maintainer takes back a wrong or abusive statement, or one made by somebody who has left the site:

```sh
backend solution stop-addressing --number <n> --problem <n>
```

`--number` is the **Solution's** and `--problem` the **Problem's**; either may be **Hidden**.
The two posts stay, and only the statement is deleted.
It may be the **Solution's** last one, which a **Member** cannot undo: its page then says that it addresses none.
The log line holds the two numbers, and never who said it.
The command exits with a failure that says so when no **Solution** has the number or it does not address that **Problem**, and then changes nothing; a number it cannot read is refused before it connects to the database.
Nothing stops a **Member** from saying it again: [block](#blocking-a-member) whoever keeps doing it.
A database backup restored later brings back the statements deleted after it was taken: run the command again for each.

### A Report about a Comment

Anyone reports a **Comment**, a **Reply** included, as they report a **Post**, and the caps count the **Reports** about both together.
The email, "Reporte del comentario <n>", gives the **Comment's** number, its address, the **Post** it is under and the command that hides it, `backend comment hide`, with the number and the reason of the **Report** already in it.
It does not quote the **Comment**: open the address to read it, and check the reason before you run the command, since it is the one the person picked.

Then [hide it](#hiding-a-comment), or [remove it](#a-request-to-remove-a-comment), as the **Report** asks for.
Removing it deletes its **Reports**, so read them first when they are still needed.

### A Report about one Image

A **Report** is about a **Problem**, a **Solution** or a **Comment**, and there is no way to report one **Image** or to hide one: a person who reports a post because of one of its **Images** says which in the text.
When the post itself is fine, erase that **Image** and leave the rest.
The steps are written for a **Problem**; a **Solution** takes the same ones, with `backend solution hide` and `backend solution unhide`:

1. Find the **Image's** key: the 32 letters and digits after `/api/v1/images/` in the address of its file, which its link on the post's page opens.
   Once the **Problem** is **Hidden**, its page answers `404` to a maintainer too, so note the key before hiding it, or read the keys in the production database's SQL studio in Sevalla, in upload order:

   ```sql
   SELECT key, description, added_at FROM problem_images
   WHERE problem_id = (SELECT id FROM problems WHERE number = <n>)
   ORDER BY added_at, key;
   ```

   For a **Solution**, the `WHERE` line is `WHERE solution_id = (SELECT id FROM solutions WHERE number = <n>)`.

2. Hide the **Problem** at once, with `backend problem hide` and the reason the **Report** gives, as [hiding](#hiding-a-problem) says.
   From the next request every one of its **Images** answers `404` to everyone but its poster, by its own address too, so this one step meets [the legal clock](#moderation).
3. Once the **Report** holds, erase it, in the production container:

   ```sh
   backend image remove --key <key>
   ```

   Its row is deleted, then its two objects, and its address answers `404` to everyone from the next request.
   It erases any **Image**, of a **Problem** or of a **Solution**, **Hidden** or shown, posted by a **Member** or by nobody, and leaves the post's "Editado el" mark as it was, since its poster did not edit.
   It cannot be taken back, and the command asks for no confirmation.
   Its log line is its output: which kind of post the **Image** was on, `problem` or `solution`, its number and the key, nothing the **Image** shows.
   A key it cannot read is refused before it connects to anything; a key no **Image** has, never one or already erased, exits with a failure that says so and changes nothing.
4. Show the **Problem** again with `backend problem unhide`, when nothing else in it breaks the **Posting rules**.

The erased **Image** still counts toward its poster's daily cap, as one they deleted themselves does.
When the whole post has to go, remove [the **Problem**](#a-request-to-remove-a-problem) or [the **Solution**](#a-request-to-remove-a-solution) instead: its **Images** go with it, and the command's log line says how many.

### A Report about a Tag

A **Tag** is text the poster of a **Problem** or a **Solution** typed, so a **Report** about one is a **Report** about that post, which says in its text which **Tag** is wrong; there is no way to report, hide or remove one **Tag** on one post ([ADR 0026](adr/0026-maintainers-define-categories-and-members-create-tags.md)).
The **Tags** are one pool for both kinds of post ([ADR 0027](adr/0027-solutions-carry-their-own-categories-tags-and-votes.md)), so each command below acts on **Problems** and **Solutions** alike.
Choose by where the harm is:

- **The word itself is the harm**, wherever it appears: a slur, a person's name, someone's phone number.
  Refuse it, which takes it off every **Problem** and every **Solution** at once and keeps it off.
- **The post is the harm**, and the **Tag** with it: hide [the Problem](#hiding-a-problem) or [the Solution](#hiding-a-solution), as for any other **Report**.
  A **Hidden** post's **Tags** are out of sight with it: from the next request they leave the most used **Tags** the forms show, which count **Problems** and **Solutions** alike, and a list of **Problems** or of **Solutions** narrowed by a **Tag** that only **Hidden** posts of its kind carry answers `404`, to their poster too.

Refusing meets [the legal clock](#moderation) on its own, since it takes effect at once.
Run this in the production container:

```sh
backend tag refuse --tag <tag>
```

The **Tag** is read as a form reads one, so its capitals and accents do not matter: `Ciclovía`, `ciclovia` and `CICLOVÍA` are one **Tag**.
In one transaction, it takes the **Tag** off every **Problem** and every **Solution** that carries it, **Hidden** ones included, deletes its row, and records its folded form as refused; it also refuses a word no post carries yet.
From then on a posting or edit form that holds it, in any spelling, is refused as not available (`etiqueta-no-disponible`), naming the **Tag** and never why; so is a word a maintainer had [merged](#merging-tags) into it.
No post's "Editado el" mark moves, since its poster did not edit, and the searched words of each **Problem** and **Solution** it touched are rewritten in the same transaction, so a search of either stops finding them by it.
A list narrowed by it answers `404`.

Its log line is its output, "a maintainer refused a Tag", with the **Tag**, how many **Problems** carried it, as `problems`, and how many **Solutions**, as `solutions`; the three Tag commands' lines are the only ones that name a **Tag**, since a maintainer typed it.
A word that cannot be a **Tag** is refused before it connects to the database, with what a **Tag** may hold: 2 to 30 letters, digits, single spaces or hyphens, beginning and ending with a letter or a digit.
Refusing the same word twice changes nothing more.

A refusal is of one word, whole: `tag refuse` knows nothing of words inside a longer **Tag**, and `la floresta` and `la-floresta` fold apart, so refuse each spelling that carries the harm.
The folded form stays in `refused_tags` for as long as the refusal holds, so the refused word itself is kept there.

A database backup restored later loses the refusals made after it was taken, and brings their **Tags** back onto their posts: refuse each again.

#### Allowing a refused Tag

To undo a refusal that was a mistake:

```sh
backend tag allow --tag <tag>
```

It forgets the refusal, so the word may be typed again; it puts the **Tag** back on no **Problem** and no **Solution**, and a post's poster adds it again by editing.
It exits with a failure that says so when the **Tag** is not refused, and then changes nothing.
Its log line is "a maintainer allowed a Tag", with the **Tag**.

### Merging Tags

Folding makes `Ciclovía` and `ciclovia` one **Tag**, but not `basuras` and `basura`: merging is the only tool against such near-copies, and it is a maintainer's judgement, taken by hand.

```sh
backend tag merge --from <tag> --into <tag>
```

In one transaction, every **Problem** and every **Solution** that carries the first **Tag**, **Hidden** ones included, carries the second in its place, once, also when it carried both; the first **Tag's** row is deleted.
The second need not exist: it is created when a post of either kind carried the first, and whenever it has a row it takes the spelling given here, so `backend tag merge --from ciclovia --into ciclovía` is also how to fix the spelling a **Tag** shows.
A **Tag** to merge into that is refused is a failure that says so, and nothing changes.

The merge is remembered: a **Member** who types the first **Tag** later, in any spelling, gets the second, silently and free of [the cap on new **Tags**](#when-the-site-closes-posting), so the next poster cannot undo it.
A later merge of the second into a third moves the first along with it, and merging the second back into the first reverses it: the second then stands for the first.
Two spellings that fold alike record no merge, since they are already one **Tag**; the command then fixes the spelling, and forgets any earlier merge of that word into another, so it is a **Tag** of its own again.
A merge can also be made before anyone uses the first word.

No post's "Editado el" mark moves, and the searched words of each **Problem** and **Solution** that carried either **Tag** are rewritten in the same transaction.
A list narrowed by the first **Tag** then answers `404`.
Its log line is its output, "a maintainer merged a Tag", with both **Tags**, as `from` and `into`, how many **Problems** carried the first, as `problems`, and how many **Solutions**, as `solutions`.
Either word that cannot be a **Tag** is refused before it connects to the database.

A database backup restored later loses the merges made after it was taken: merge again.

### A bad Avatar

An **Avatar** shows on its **Member's** **Public page** and beside their **Comments**, and neither has a form to report it, since a **Report** about a **Comment** is about its text ([ADR 0021](adr/0021-a-members-public-page-lives-at-their-folded-username-and-is-not-indexed.md)), so a bad one reaches the **Operator** by email.
Remove it, in the production container:

```sh
backend member remove-avatar --username <name>
```

It clears the **Member's** **Avatar** at once, as their own "Quitar la foto" does, and then deletes its object; its address answers `404` from the next request.
The name is matched as the site matches one, so its capitals and accents do not matter.
It logs the id the **Member** has, never the **Username**; a **Member** with no **Avatar** or no **Member** with that **Username** exits with a failure that says so and changes nothing.
The **Member** can set another, within their 3 changes a day: when the **Avatar** was abuse, [block them](#blocking-a-member) too, which stops them setting one and leaves them able to remove theirs.
A block alone leaves the **Avatar** in place.

### Proving that the site's email reaches the Operator

**Reports** and the cap warnings reach the **Operator** by email, from `OPERATOR_EMAIL_FROM` to `OPERATOR_EMAIL_TO`, the way `LOGIN_CODE_SENDER` says the site sends email.
To prove the sending policy, both addresses and the mailbox without waiting for a **Report**, run this in the production container:

```sh
backend operator email-test
```

It sends one fixed message, "Prueba del correo al Operador", and exits with a failure when SES refuses it; the log says why, without what SES wrote.
It needs no database.
With `LOGIN_CODE_SENDER=log`, as in the local stack, the message is written to the log instead.

### Reading the stored Reports

Every **Report** is stored before it is emailed, so none is lost when the emails stop at the site-wide cap or fail.
To read the ones received since a date, run this in the production container:

```sh
backend report list --since <YYYY-MM-DD>
```

It prints each **Report** received since the start of that day in UTC, oldest first: when it was received, whether it is about a **Problem**, a **Solution** or a **Comment** and its number, its path on the site, such as `/soluciones/<n>-<slug>` or `/soluciones/<n>-<slug>/comentarios/<n>`, the reason, the reply address and the text.
A date written any other way is refused before the command connects to the database.
The hourly cleanup clears a **Report's** client 24 hours after it was received and deletes the **Report** after a year, so the list reaches back a year at most.
The **Reports** about a **Removed** **Problem**, **Solution** or **Comment** are deleted with it.

### When the site closes posting

The whole site takes 60 **Problems** an hour and 200 a day ([ADR 0019](adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
The **Problem** that reaches either cap is posted, logged as a warning and emailed to the **Operator**, "El sitio llegó a su límite de problemas"; then nobody can post one until the window rolls over, while reading and **Reports** stay open.
**Solutions** have the same two caps, counted apart, and their email is "El sitio llegó a su límite de soluciones": either kind can close while the other stays open, and saying that a **Solution** already on the site addresses a **Problem** stays open too.
The email is sent once per cap reached, and nothing is lost if it fails.
**Comments**, **Replies** included, have caps of their own: 200 an hour and 600 a day across the site, under **Posts** of both kinds together, and their email is "El sitio llegó a su límite de comentarios".
If the flood is abuse, hide what should not be there and block who posted it, as below.

Two more limits are each **Member's** alone, so neither closes the site nor emails the **Operator**:

- Saying that a **Solution** already on the site addresses another **Problem**: once a minute and 10 times a day, or 5 on their first day.
  It is counted from the log `address_statements`, so one they undid still counts.
- Checking a **Repository**: 20 a day, counted from `repository_checks` whatever the host answered, or if it could not.
  A check refused without a request, while the host's limit is spent, spends nothing.

A **Member** may also create 20 **Tags** a day that nobody has used before, on **Problems** and **Solutions** together, in a rolling 24 hours, counted from the log `tag_creations`, which holds who and when and never the **Tag** ([ADR 0019](adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
Reusing a **Tag** is free, and there is no site-wide cap on new **Tags**, so nothing about them closes the site or emails the **Operator**; a form that would pass a **Member's** cap is refused whole, `limite-etiquetas`, and creates nothing.

Uploads of pictures have caps of their own: the whole site takes 100 an hour and 300 a day, **Images** and **Avatars** together ([ADR 0024](adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)).
The upload that reaches either is kept, logged as a warning and emailed to the **Operator**, "El sitio llegó a su límite de fotos"; then nobody can add an **Image** or set an **Avatar** until the window rolls over, while posting, reading and removing an **Avatar** or deleting an **Image** stay open.
If the flood is abuse, [erase the Images](#a-report-about-one-image) or hide the [**Problems**](#hiding-a-problem) and [**Solutions**](#hiding-a-solution) they are on, and block who uploaded them.

### When the hosts of Repositories stop answering

Proposing a **Solution** asks GitHub, GitLab.com or Codeberg about its **Repository**, with no account, so each host limits us by the address production calls from.
When a host does not answer, the **Member** is told that the **Repository** could not be checked (`repositorio-sin-respuesta`) and nothing is posted; everything else on the site goes on, the other two hosts included.

| Host | Requests without an account, as documented or answered on 2026-12-16 |
|---|---|
| GitHub | [60 an hour](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) |
| GitLab.com | [60 an hour](https://docs.gitlab.com/user/gitlab_com/rate_limits/), and 500 a minute; its headers report only the limit of a minute |
| Codeberg | 2,000 every 10 minutes, as its answers say |

A check takes one request, or two when the **Repository** was renamed.
The site-wide cap lets 60 **Solutions** an hour through and a check need not end in a post, so a busy hour can spend GitHub's or GitLab.com's allowance.

Every check logs "the check of a Repository ended", in Sevalla's runtime logs, with the `host`, the `outcome`, `duration_ms` and `allowance_left`, the requests the host says are left; never the path.
One whose `outcome` is "could not answer" is a warning, with the `reason`:

- **"its limit is spent"**: the host is not asked again before the time it names, or for a minute when it names none, and the checks meanwhile are refused without a request.
  Those spend none of a **Member's** 20 checks a day; the one whose own request spent the limit does.
  Wait: it opens by itself.
  Do not restart the application to hurry it, since a restart forgets the wait, and GitHub bans who goes on asking.
- **"it did not answer in time"**, **"it cannot be reached"** or a status: the host is slow or down.
  Look at its status page and wait.
- **"its answer cannot be read"**, **"its answer is too long"**, **"its answer was cut short"**, **"it redirected twice"** or **"it redirected to another host, or to nowhere"**: one alone is that **Repository** or a broken connection; again and again, the host changed its API and the adapter needs a fix.

To learn whether strangers share the address production calls from, compare `allowance_left` in two checks of GitHub within the same hour: when it fell by more than two for each check logged since, they do.
GitLab.com's number cannot tell, since it counts the limit of a minute.

When a limit runs out often, the way out is a token, which the host counts by its own account: GitHub and GitLab.com both document 5,000 requests an hour with one.
The site cannot use one today, so it is a change to make and not a setting:

1. Open an issue, since [ADR 0025](adr/0025-posting-a-solution-asks-the-repositorys-host-and-is-refused-when-it-cannot-answer.md) says the calls are anonymous and has to be amended.
2. Create the token under an account of the org, not a person's, able to read public **Repositories** and nothing else.
   One that can do more would do more harm if it leaked.
3. Send it from `live_hosts.rs`, to its own host alone, read from a secret environment variable that Terraform sets before the code reads it ([ADR 0007](adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)).

### Hiding a Problem

A **Report** that holds is acted on by hiding the **Problem** it is about, with the number its email's link shows; one about a **Solution**, by [hiding the **Solution**](#hiding-a-solution), and one about a **Comment**, by [hiding the **Comment**](#hiding-a-comment).
A **Report** of personal data runs against [the legal clock](#moderation).
Run this in the production container:

```sh
backend problem hide --number <n> --reason <reason> [--note <text>]
```

The reason is one of `personal-data`, `spam`, `offensive-or-illegal` and `other`, the reasons a **Report** gives.
The note is for maintainers; the person who posted the **Problem** sees neither it nor the reason.
The command records when, why and the note on the **Problem**, and logs the number, the reason and whether a note was given, never the note itself.
From then on the **Problem** is out of the list, its count and the sitemap, and its address answers the same `404` as a number never given ([ADR 0018](adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md)); a **Report** sent from a form left open is not stored.
The one exception is the **Member** it is **posted by**: logged in, they still see it at its address, with a notice that the site's team hid it and the **Operator's** address to write to if they think it a mistake, and no way to report it; nothing is emailed to them.
If they leave the site, nobody sees it any more.
Its **Reports** stay in `backend report list`, until it is removed.

To show a **Problem** again when a hide was a mistake:

```sh
backend problem unhide --number <n>
```

It clears all three, logs the reason the **Problem** had been hidden for, and the **Problem** gets its address back.
Each command exits with a failure that says so when no **Problem** has the number, or when the **Problem** is already in that state, and then changes nothing; a number or a reason it cannot read is refused before it connects to the database.
A database backup restored later loses the hides made after it was taken: hide those **Problems** again.
It also hides again the **Problems** shown again after it: unhide those again.

### Hiding a Solution

A **Solution** is hidden and shown again as [a **Problem**](#hiding-a-problem) is, with the same reasons, the same note and the same refusals, by the number its address, `/soluciones/<n>`, shows:

```sh
backend solution hide --number <n> --reason <reason> [--note <text>]
backend solution unhide --number <n>
```

**Solutions** are numbered apart from **Problems**, so check which command the number belongs to: the email of a **Report** and `backend report list` both say which kind it is about.
From then on its address answers the same `404` as a number never given, except to the **Member** it is **posted by**, who sees it marked as **Hidden** and may remove it but not edit it.
It leaves the list and the count of every **Problem** it addresses, for everybody, its poster included, and so it leaves the list of every **Solution**, each **Category's** list of them, search and the sitemap.
Its **Repository** cannot be posted again meanwhile, nor can anyone say that it addresses another **Problem**: whoever tries, its poster included, is told that the **Solution** is not available and not why.
A **Report** sent from a form left open is not stored, and the **Reports** it already has stay in `backend report list` until it is removed.
Nothing said about it is deleted, so showing it again brings it back on every **Problem** it addresses that is not **Hidden** itself.
Hiding a **Problem** works the same way across the two: it leaves the **Solutions** that address it, which stay, even one left showing no **Problem**.
Each stays in the list of every **Solution**, narrowed or not, since that list narrows by the **Solution's** own **Categories** and **Tags**.

The log line holds the number, the reason and whether a note was given, never the note, the **Repository**, the name or the description.
A database backup restored later loses the hides made after it was taken and undoes the unhides, as for a **Problem**: run them again.

### Hiding a Comment

A **Comment**, a **Reply** included, is hidden and shown again the same way:

```sh
backend comment hide --number <n> --reason <reason> [--note <text>] [--with-replies]
backend comment unhide --number <n> [--with-replies]
```

The number is the last one in the **Comment's** address, `/problemas/<address>/comentarios/<n>` or the same under `/soluciones/`; the reasons and the note are those of a **Problem**.
From the next request only the **Member** it is **posted by** reads it, in its place, marked "Oculto" and with the address to write to if they think it a mistake.
To everyone else, whoever posted the **Post** included, its address answers `404`, and the thread says "Este comentario no está disponible" in its place while a **Reply** under it is in view, and nothing otherwise.
It leaves the thread's count of **Comments**, still counts toward its **Member's** caps and toward the 100 **Replies** of the **Comment** above it, and takes no **Reply** until it is shown again.
While it is **Hidden**, its **Votes** are kept, nobody casts or withdraws one, and its place in the thread is that of a **Comment** with none; only the page that confirms its removal says how many it has, to its own **Member**.

- **Without `--with-replies`** the **Replies** under it stay as they are, since they are other **Members'** words.
- **`hide --with-replies`** hides them too, with the same reason and note; one that was already **Hidden** keeps its own.
  To hide the **Replies** of a **Comment** that is already **Hidden**, hide each by its own number.
- **`unhide --with-replies`** shows the **Replies** that were **Hidden** together with the **Comment**, and never one **Hidden** for its own reason.
  An `unhide` without it leaves them **Hidden**, each from then on for its own reason: show each by its own number.

It adds nothing for a **Reply**, which has none under it.

The log line holds the number, the reason, whether a note was given to a hide, and how many **Replies** were hidden or shown with it, never the note, a text or a name.
Each command exits with a failure that says so, and changes nothing, when no **Comment** has the number, when it is already **Removed**, even while a line stands in its place, or when it is already in that state; a number or a reason it cannot read is refused before it connects to the database.
A database backup restored later loses the hides made after it was taken and undoes the unhides, as for a **Problem**: run them again.

### Blocking a Member

A **Member** who abuses the site, such as by posting spam again after a hide, is stopped from writing by blocking them ([ADR 0020](adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)).
Run this in the production container:

```sh
backend member block --username <name> --reason <reason> [--until <date>] [--hide-posts]
```

The reason is one of `personal-data`, `spam`, `offensive-or-illegal` and `other`, the reasons a **Report** gives.
A block carries no note, so that nothing written about a person is kept.
It is recorded on every **Login** the **Member** has, and lasts a year, or until 00:00 UTC of the date given as `YYYY-MM-DD`, which must be a later day than today in UTC.
Blocking a **Blocked** **Member** again renews the block with the new reason and date; it is how a block is kept past its date.
The hourly cleanup lifts a block once its date has passed, and from that moment it stops nobody.

To clean up after a flood in one step, add `--hide-posts`: the same transaction hides every **Problem**, every **Solution** and every **Comment** the **Member** posted, their **Replies** included, with the block's reason and no note.
What is already **Hidden** keeps its own reason, note and time.
The **Replies** other **Members** wrote under those **Comments** stay in view, under the line "Este comentario no está disponible"; the **Blocked** **Member** still sees their own **Comments**, marked "Oculto".
Either the block and every hide are recorded, or nothing is.
A post or a **Comment** the **Member** was sending at that very moment may still land shown, since the site may have checked for a block just before: hide it by its number.
What the **Member** said that other people's **Solutions** address stays.
Unblocking shows none of them again: unhide each [**Problem**](#hiding-a-problem), each [**Solution**](#hiding-a-solution) and each [**Comment**](#hiding-a-comment) that deserves it, by its number.
Each of their **Replies** needs its own number too, since `backend comment unhide --with-replies` does not show one the block hid.
Without `--hide-posts`, everything they posted stays visible.

The command logs the id the **Member** has, the reason and when the block lapses, never the **Username**; with `--hide-posts`, also how many **Problems**, **Solutions** and **Comments** it hid, as `problems_hidden`, `solutions_hidden` and `comments_hidden`; what was already **Hidden** is not counted.
A **Blocked** **Member** keeps their sessions, is still sent **Login codes**, and can still read, see their profile, accept a changed **Privacy notice**, send a **Report**, remove what they posted and their **Comments**, undo what they said a **Solution** addresses and leave the site; nothing the site shows tells them they are **Blocked** until they try to write.

To lift a block that was a mistake:

```sh
backend member unblock --username <name>
```

The name is matched as the site matches one, so its capitals and accents do not matter.
Each command exits with a failure that says so when no **Member** has that **Username**, and `unblock` when the **Member** is not **Blocked**, and then changes nothing; a reason or a date it cannot read is refused before it connects to the database.
A database backup restored later loses the blocks made after it was taken: block those **Members** again.
It also undoes the unblocks made after it, by **Username** or by address, since the backup still holds those blocks and re-applying a leave lists a **Blocked** **Login** again: run those unblocks again.

#### Removing a Blocked Member's Votes

A block stops a **Member** casting or withdrawing a **Vote**, but the **Votes** they already cast keep counting, so a block for something else does not rewrite the counts.
When the **Votes** themselves were the abuse, such as many **Members** pushing one **Problem** or one **Solution** up the list ordered by **Votes**, or one **Comment** up a thread, block each of them first, then remove their **Votes**.
Each **Vote** records when it was cast, in `votes.cast_at` for one on a **Problem**, `solution_votes.cast_at` for one on a **Solution** and `comment_votes.cast_at` for one on a **Comment**, which nothing on the site shows: read it in the production database's SQL studio in Sevalla to see whether many arrived within a minute.
Then, for each **Member**:

```sh
backend member remove-votes --username <name>
```

It deletes every **Vote** of that **Member**, on every **Problem**, every **Solution** and every **Comment**, **Hidden** ones included, in one transaction, and the counts drop at once.
It refuses a **Member** who is not **Blocked**, with a failure that says to block them first with `backend member block`, and changes nothing, so a mistyped **Username** cannot erase an honest **Member's** **Votes**.
A block that has passed its date stops nobody, so the command refuses its **Member** too, even before the hourly cleanup lifts it.
It is a command of its own rather than an option of `member block`, as `--hide-posts` is: that the **Votes** were the abuse is often seen only after the block, and blocking again would renew it.
A **Blocked** **Member** who holds no **Votes** is answered that nothing changed, with success; no **Member** with that **Username** is a failure.
The name is matched as the site matches one, so its capitals and accents do not matter.
The command logs the id the **Member** has and how many **Votes** it removed, as `votes_removed` for those on **Problems**, `solution_votes_removed` for those on **Solutions** and `comment_votes_removed` for those on **Comments**, never the **Username**.
Unblocking gives none of the **Votes** back; a **Member** who left the site while **Blocked** has none left to remove, since leaving erased them.
A database backup restored later brings back the **Votes** removed after it was taken: run the command again for each of those **Members**.
After a rollback to a release from before **Votes** on **Comments**, the command leaves those: run it again once the newer release is back.

#### When a Blocked Member leaves the site

Leaving the site is no way around a block.
When a **Blocked** **Member** leaves, each of their **Logins** joins the block list with the block's reason and date: an HMAC-SHA-256 of the Login under `BLOCK_LIST_KEY`, so the list holds no email address, no **Username** and no date of leaving.
Someone who becomes a **Member** again through a listed Login picks a **Username** and consents like anyone else and starts **Blocked**, with the same reason and date, and their entry leaves the list; through another email address they are not **Blocked**.
The hourly cleanup deletes an entry once its date has passed.

There is no **Username** to name them by any more, so to lift such a block that was a mistake, give the address they logged in with:

```sh
backend login unblock --email <address>
```

The address is read as the site reads one, so its capitals and the spaces around it do not matter, and its hash is looked up on the list.
The command exits with a failure that says so when the list holds no entry for it, and then changes nothing; an entry is gone once its date has passed or the person has come back, and someone who has not left is unblocked by **Username**.
Its log line names nobody.

`BLOCK_LIST_KEY` is a secret Terraform generates, which no human sees.
Losing or replacing it voids the list: every departed **Blocked** **Login** on it then comes back unblocked ([ADR 0020](adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md) accepts this).

## Adding or renaming a Category

The **Categories** are a fixed list that maintainers own ([ADR 0026](adr/0026-maintainers-define-categories-and-members-create-tags.md)): the table `categories`, filled by migrations, never by the seed or a command.
Each has a slug that is in every address and never changes, a Spanish name that may, and a position in the list.
A **Category** is never deleted while a **Problem** or a **Solution** is filed under it, and the database refuses it; "Otro" (`otro`) is the one the code names, and it is chosen alone.

Both changes are a new migration in `backend/migrations/` in a pull request, as any schema change is ([ADR 0007](adr/0007-migrations-run-as-a-pre-deploy-job-with-expand-contract.md)); a migration already on `main` is never edited.
Begin it with the `SET LOCAL lock_timeout` and `statement_timeout` lines the other migrations carry, run `just gen` after writing it, and `just check`.
`tests/schema.rs` and `tests/categories.rs` hold the list of **Categories** by slug and name, so change them in the same pull request.

To add one, insert its row.
`position` is unique but checked at commit, so the same migration may move "Otro" to stay last:

```sql
UPDATE categories SET position = 13 WHERE slug = 'otro';
INSERT INTO categories (slug, name, position) VALUES ('vivienda', 'Vivienda', 12);
```

The slug is lowercase words of `a` to `z` joined by single hyphens, which the table checks.
The API reads the list from the table, in `position` order, so nothing else changes.

To rename one, update its name, and in the same migration rewrite the searched words of every **Problem** and every **Solution** filed under it, which hold the **Category's** name and which nothing else rewrites ([ADR 0023](adr/0023-search-folds-text-itself-and-every-database-runs-the-c-locale.md)).
They are the words the repository's `classify` writes for either kind, in `backend/crates/api/src/problems/infrastructure/storage.rs`: the names of the post's **Categories** by `position`, then its **Tags'** display forms by folded form, joined by spaces.

```sql
UPDATE categories SET name = 'Movilidad, tránsito y transporte' WHERE slug = 'movilidad';

UPDATE problems
SET classification = concat_ws(' ',
    (SELECT string_agg(categories.name, ' ' ORDER BY position)
     FROM problem_categories JOIN categories ON slug = category_slug
     WHERE problem_id = problems.id),
    (SELECT string_agg(display, ' ' ORDER BY folded)
     FROM problem_tags JOIN tags ON tags.id = tag_id
     WHERE problem_id = problems.id))
WHERE id IN (SELECT problem_id FROM problem_categories WHERE category_slug = 'movilidad');

UPDATE solutions
SET classification = concat_ws(' ',
    (SELECT string_agg(categories.name, ' ' ORDER BY position)
     FROM solution_categories JOIN categories ON slug = category_slug
     WHERE solution_id = solutions.id),
    (SELECT string_agg(display, ' ' ORDER BY folded)
     FROM solution_tags JOIN tags ON tags.id = tag_id
     WHERE solution_id = solutions.id))
WHERE id IN (SELECT solution_id FROM solution_categories WHERE category_slug = 'movilidad');
```

`tests/schema.rs` runs this block against the dev seed, so it stays true to the tables.
Should `classify` write other words by then, write those, since it is the truth; when `position` changes the order of the list, the same rewrite holds for every post filed under a **Category** that moved.
Without it, search goes on finding those posts by the old name and not by the new one, with no error.
The addresses and links keep working through a rename, since they carry the slug.

## A Member who asks by email to leave the site

A **Member** who can log in leaves the site themselves, from the page "Dejar el sitio" of their profile leads to; when they have **Comments**, a box there removes them all too, and to remove only some they do it first, from the private list that page links to.
One who cannot, because they lost their mailbox, writes to the Operator, who runs this in the production container, whose environment already has what the command needs:

```sh
backend member leave --username <name> [--remove-comments]
```

It runs the same erasure as the "Sí, dejar el sitio" button ([ADR 0017](adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md)), all of it or nothing, and logs the id the Member had.
The name is matched as the site matches one, so its capitals and accents do not matter.
When no Member has that Username it changes nothing and exits with a failure.
What they posted stays without their name, their **Comments** included, unless `--remove-comments` is given.
That option does what the box "Eliminar también mis comentarios" of the page does: every **Comment** of theirs is **Removed** with them, those under a **Hidden** post included, each leaving the record that [removing one](#a-request-to-remove-a-comment) leaves, and the **Replies** of other **Members** stay under "Comentario eliminado".

The page asks everyone who has **Comments**, so ask too: before running the command, answer the email saying that their **Comments** stay without their name unless they want them all removed, and that afterwards only the site's team can remove one.
Give `--remove-comments` only when they say so, since a **Removed** **Comment** does not come back; when they do not answer that, leave without it, as the box is unticked.
Afterwards nothing says which **Comments** were theirs, so the choice cannot be made later: a maintainer can only remove one at a time, with [`backend comment remove`](#a-request-to-remove-a-comment), by the number whoever asks gives.
An option it cannot read stops the command before it changes anything.

Record the request in the Operator's log with the date received, the right asked for, whether their **Comments** were removed, the date answered, the outcome and that id; never the email address or the Username.

## Restoring a database backup

A backup holds every **Member** who left the site after it was taken, as they were before they left, and every **Problem**, **Solution** and **Comment** removed after it was taken, as it was before it was removed.
Restoring it must bring back neither ([ADR 0017](adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md), [ADR 0022](adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)), so every leave and every removal is applied again afterwards.
The restored database cannot say which those are: its own records of departures and removals are as old as the backup.
Four lists are therefore saved from the database that is about to be replaced, and applied again to the restored one in this order: the departures, the removals of **Comments**, those of **Problems** and those of **Solutions**.
Save all four, restore, apply the leaves again, then the three lists of removals, then reconcile the pictures.
The pictures are not in the backup: they live in the bucket, which a restore does not touch ([ADR 0024](adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)), so the restored rows and the stored objects no longer agree until step 9.

Every command below runs in the production container, like the one above.

1. Save the departures list; this step and the next are the last things done before the restore:

   ```sh
   backend member departures
   ```

   It prints one line per departure that still holds the id the Member had: the id, a space, and when they left, and then, when they had their **Comments** removed, a space and the word `comments`.
   Copy the output to a file outside the database and outside the container, which a restart empties.
   The logs share that output, so check that every line of the file is an id and a time, with or without `comments`, and remove any that is not.
   A Member who leaves between this step and the restore is not in the list, and the restore brings them back.
   An empty output means nobody left in the last 8 days, and then steps 5 and 6 have nothing to do.
2. Save the three removals lists, from the day the backup was taken or any day before it:

   ```sh
   backend comment removals --since <YYYY-MM-DD>
   backend problem removals --since <YYYY-MM-DD>
   backend solution removals --since <YYYY-MM-DD>
   ```

   The second prints one line per **Problem** removed since the start of that day in UTC, earliest first: its number, a space, when it was removed, and, when a maintainer removed it, a space and the reason.
   The third prints the same for the **Solutions**, each line starting with the word `solution`, and the first for the **Comments**, those that went with their **Post** included, each line starting with the word `comment`, so that none of the lists can be applied as another.
   They log nothing when they succeed, so the output is the list alone; copy each to a file of its own, as for the departures.
   The records of removals are never deleted, so a day before the backup only lists more: a removal the backup already holds is skipped in step 7.
   The lists hold no **Member** and no text.
   A **Problem**, a **Solution** or a **Comment** removed between this step and the restore is not in its list, and the restore brings it back: remove it again with `backend problem remove`, `backend solution remove` or `backend comment remove`.
3. Restore the backup in Sevalla.
   A restore replaces all the data, so whoever became a Member after the backup is gone and logs in as a new person.
4. If a migration was deployed after the backup was taken, the restored schema is older than the release, and the next commands refuse to run against it.
   Run `backend migrate` first, as every deploy does.
5. Apply the leaves again, at once, by handing the saved list to the command on its standard input:

   ```sh
   backend member reapply-leaves < departures.txt
   ```

   Where no file can be brought into the container, run it without the redirection, paste the list and end the input with Ctrl-D.
   Each Member in the list whom the backup brought back is erased as leaving erased them, a **Login** the backup holds as **Blocked** joining the block list again, and each departure the backup did not hold is recorded again with the time the Member left.
   Their **Comments** stay, **posted by** nobody, or, on a line that ends in `comments`, are **Removed** again, as leaving left them; a line without the word, as every one saved by an older release is, lets them stay.
   The log line says how many departures were listed and how many Members were erased again.
   A line that is not an id and a time, with or without `comments`, stops the command before it changes anything, and the error names the line.
   A release from before the word existed, as after a rollback, refuses a line that has it: run this step with the release that wrote the list.
   Until it has run, a Member the backup brought back can use the site again with the sessions it also brought back.
6. Run step 5 a second time and check that it reports no Member erased again.
   Running it twice changes nothing more, so it is also what to do when the first run failed half way.
7. Apply the removals again, after the leaves, so that no record written again names a **Member** who left, the **Comments'** first:

   ```sh
   backend comment reapply-removals < comment-removals.txt
   backend problem reapply-removals < problem-removals.txt
   backend solution reapply-removals < solution-removals.txt
   ```

   Each is fed as step 5 is, Ctrl-D included, and refuses the others' lists.
   The **Comments** go before the posts because removing a post again erases every **Comment** still under it, with the date and the reason of the post's removal: one removed by itself before its post would lose its own.
   First each command keeps every number up to the highest listed taken, so a new post or **Comment** cannot be given a **Removed** one's number; one posted between the restore and this step may already hold such a number and would be erased, so run it at once.
   Then each listed **Comment** the backup brought back is erased again, as `backend comment remove` erases one: with its text, its **Votes** and its **Reports**, and with "Comentario eliminado" in its place while a **Reply** stays under it.
   Each listed **Problem** is erased again, as `backend problem remove` erases one, with the **Comments** under it, its **Votes**, its **Reports** and the statements that **Solutions** address it, and each record is written with the listed date and reason; a number the restored database already records as **Removed** is skipped, and so is one it does not hold, as "What this cannot repair" below says.
   Each listed **Solution** is erased again the same way, as `backend solution remove` erases one.
   Each log line says how many removals were listed and how many posts or **Comments** were removed again.
   A line it cannot read stops the command before it changes anything, and the error names the line.
8. Run step 7 a second time and check that none of the commands reports anything removed again.
   Running it twice changes nothing more, so it is also what to do when the first run failed half way.
9. Reconcile the pictures with the store, last, once the leaves and the removals have dropped their rows again:

   ```sh
   backend image reconcile
   ```

   It deletes the row of every **Image**, of a **Problem** or of a **Solution**, whose store lacks either of its two objects, and clears the key of every **Avatar** whose object is missing, so no page shows a broken picture; until it has run, such a picture answers `503`.
   Those are the pictures deleted after the backup was taken: by their poster, by `backend image remove` or `backend member remove-avatar`, or replaced by a newer **Avatar**.
   No "Editado el" mark is set, and the upload log keeps its rows.
   Its log line says how many **Image** rows it dropped, in all and on **Problems** and **Solutions** apart, and how many **Avatar** keys it cleared, never whose.
   It drops nothing and exits with a failure when the store cannot be listed, or when the store holds no object at all while rows point at pictures: that is also what a wrong `IMAGE_STORE` or bucket variable answers, so check them before anything else.
   Running it twice changes nothing more.
10. Delete the saved lists: the departures list holds the ids of people who left.

What this cannot repair:

- If the database could not be read before the restore, there are no lists.
  Write the departures list by hand from the Operator's log of emailed requests, one line per request to leave, as `<Member id> <time>` with the time in RFC 3339, such as `2026-12-10T15:04:05Z`, and a space and `comments` after it when their **Comments** were removed.
  List no leave older than 8 days: the backup already holds it, and its departure, which has forgotten the id, would be recorded a second time.
  A leave made with the "Sí, dejar el sitio" button since the backup is then not applied again, and the Member is back until they leave once more.
  Likewise, a removal made since the backup is then not applied again: remove again with `backend problem remove`, `backend solution remove` or `backend comment remove` each one the Operator knows of, such as those answering an emailed request.
- A Member who both joined and left after the backup has their departure recorded again, but not their **Username** retired again: the list holds no names.
- A **Comment** removed after the backup, by whoever removed it or with its post, whose **Member** then left with their **Comments** removed, is removed again in step 5, so its record has the date of the leave and no reason, and step 7 skips it.
- A departure forgets its Member id after 8 days, a day more than the 7 days Sevalla keeps a backup.
  Keeping backups longer means lengthening that window first.
- A **Problem**, a **Solution** or a **Comment** both posted and removed after the backup is not in the restored database, so step 7 writes no record for it: the list does not say when it was posted.
  Its number stays taken, but it no longer counts toward its poster's caps, and `backend problem remove`, `backend solution remove` or `backend comment remove` then answers that nothing has its number rather than that it is already **Removed**.
- A **Problem**, a **Solution** or a **Comment** posted after the backup and never removed is lost with the restore, and its number can be given again.
- A statement that a **Solution** addresses a **Problem**, undone by its **Member** or deleted by a maintainer since the backup, returns with it, and no list names it: delete it again with `backend solution stop-addressing` when the Operator knows of it.
- A picture uploaded after the backup is lost: an **Image** added since, and an **Avatar** set since, whose **Member** is shown with the **Avatar** the backup holds when its object is still stored, and with none otherwise.
  Its object has no row any more, and the hourly cleanup deletes it; nothing can bring it back, since the bucket has no backup.
- A picture deleted after the backup does not come back either: its object is gone, and step 9 drops the row the backup brought back.

## The pictures' store

The pictures of **Images** and **Avatars** are kept in a private Sevalla object storage bucket, on Cloudflare R2, which only the API reads and writes ([ADR 0024](adr/0024-images-are-served-by-the-api-from-a-private-bucket-and-only-a-cleaned-copy-is-kept.md)); the README says [how it is created](../README.md#production-setup).
Only a cleaned JPEG of each picture is kept, never the file a **Member** sent.
The row in the database is the truth: the API finds an object only through its row, so a picture whose row is gone answers `404` from the next request, whatever the bucket still holds.

### Losing the bucket loses every picture

The bucket has no backup, and Sevalla keeps no versions or trash of its objects: a deleted object is gone for good, and a deleted bucket takes every picture with it.
`prevent_destroy` in `infra/production/` is the guard: no plan may destroy or replace the bucket, and no CI key may create, change or delete it ([ADR 0004](adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)).
Never remove that guard, or replace the bucket, unless losing every picture is the point.
If the bucket is lost all the same, every picture answers `503` until `backend image reconcile` drops their rows; it refuses to run against a store that holds nothing while rows point at pictures, so it cannot be used for this, and the rows are cleared by hand in the SQL studio: `DELETE FROM problem_images` and `UPDATE members SET avatar_key = NULL`, once the bucket is known to be gone and not just misnamed.

### The hourly cleanup

`backend serve` runs the cleanup when it starts and every hour after.
Its **Tags'** step deletes the rows of the log of new **Tags** older than a day, then every **Tag** no **Problem** and no **Solution** carries, **Hidden** ones counted, which an edit or a removal leaves behind only when run by a release from before **Tags**, as after a rollback; it logs "the cleanup deleted Tags no post carries" with how many, when there were any.
Its step for **Solutions** deletes the checks of **Repositories** and the rows of the log of statements a day old or more, which no cap counts any more; the statements themselves stay.
Three steps clear who posted it from the record of every **Removed** **Problem**, **Solution** and **Comment** posted more than 24 hours ago, which no cap counts any more; the records themselves stay.
Its step for **Comments** also deletes any **Vote** on a **Removed** **Comment** whose line stays in the thread, which a removal leaves behind only when run by a release from before **Votes** on **Comments**, as after a rollback.
Its pictures' step lists the bucket and deletes every object more than an hour old that no **Image** and no **Avatar** points at, then deletes the rows of the upload log older than a day, which no cap counts any more.
The hour spares an upload between writing its objects and its row.
An erasure deletes the row first and then the objects, at once; the cleanup is what finishes one whose delete failed, or an upload that stopped half way, within the hour.
It logs "the cleanup deleted the pictures no row points at" with how many, never whose.
A failure is logged at error, "the cleanup could not delete the pictures no row points at", and the next run tries again: when it repeats, the bucket or its variables are wrong, and erased pictures whose delete failed are staying in it, against what the **Privacy notice** promises.

### If the bucket's S3 keys leak

**Unproven: nobody has done this yet.**
Whoever does it first corrects this section with what actually happened.

`IMAGE_STORE_ACCESS_KEY_ID` and `IMAGE_STORE_SECRET_ACCESS_KEY` read and write the whole bucket: whoever holds them can fetch every picture, those of **Hidden** **Problems** and **Solutions** included, and put or delete any object.
They reach nothing else: not the database, not the application.
Sevalla returns them only when it creates a bucket, and the Terraform provider has no way to roll them, so the only new keys Terraform can follow are a new bucket's:

1. In a pull request, declare a second bucket beside `sevalla_object_storage.images` in `infra/production/`, with its own guard, and scope the CI keys' `OBJECT_STORAGE:READ` in `infra/access/` to it too; apply both by hand, as the README's maintainer-local apply does.
   The application still uses the old bucket.
2. Copy every object from the old bucket to the new one, keys unchanged, with any S3 client given both buckets' keys from state.
3. In a second pull request, set the application's `IMAGE_STORE_*` variables from the new bucket, apply it by hand and deploy, so the API restarts on it.
4. Copy again what was uploaded between the two copies, then run `backend image reconcile` to drop the rows of anything still missing.
5. Last, in a third maintainer-local apply, remove the old bucket's guard and the old bucket, which deletes it with every object in it and makes the leaked keys worthless.

Until step 5 the leaked keys still work; if a picture is known to be at risk, erase it first.
Sevalla's own API can roll a bucket's S3 keys (`OBJECT_STORAGE:UPDATE` allows it, [ADR 0004](adr/0004-terraform-state-on-gcs-with-scoped-sevalla-keys.md)), and that is quicker, but Terraform's state keeps the old ones and the next apply would set them back on the application.

### No CDN or edge caching for the application

A picture stops answering on the next request because every request reaches the API, which reads the row; responses say `Cache-Control: private, no-cache`.
Turning on Sevalla's CDN or edge caching for the application would break that: a cached copy of a picture, or of a page, would go on answering after the **Problem** is **Hidden** or the picture erased.
Leave both off.
If a later need turns them on, the pictures' routes under `/api/v1/images/` and `/api/v1/avatars/` must bypass the cache, and the response headers at Sevalla's edge must be checked to still say nothing is cached.

## Adding a maintainer

The path is in [CONTRIBUTING](../CONTRIBUTING.md#the-path-to-maintainer).
Once agreed:

- Add the person to the `@redplanettribe/maintainers` team, which CODEOWNERS names for every path, so no CODEOWNERS change is needed.
- Merge the pull request that adds them to CONTRIBUTING's Maintainers list.
- Share the Namecheap access above if they should be able to recover the domain.

With a second maintainer, the review rules CONTRIBUTING describes take effect: split the `main` ruleset into the checks ruleset and a review ruleset requiring one code-owner approval with stale approvals dismissed, and give the Renovate App a bypass on the review ruleset so its automerges still land.
