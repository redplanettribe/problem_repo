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
| `backend problem hide --number <n> --reason <category> [--note <text>]` | [Hides a **Problem**](#hiding-a-problem) |
| `backend problem unhide --number <n>` | Shows a **Hidden** **Problem** again |
| `backend problem remove --number <n> --reason <category>` | [Removes a **Problem**](#a-request-to-remove-a-problem), which erases it and cannot be taken back |
| `backend image remove --key <key>` | Erases one **Image**, by the key its address shows, and leaves its **Problem** as it was; it cannot be taken back |
| `backend image reconcile` | After a database restore, drops every **Image** and clears every **Avatar** whose object the store no longer holds, and says how many |
| `backend member block --username <name> --reason <category> [--until <date>] [--hide-posts]` | [Blocks a **Member**](#blocking-a-member), and hides what they posted |
| `backend member remove-votes --username <name>` | [Removes every **Vote** of a **Blocked** **Member**](#removing-a-blocked-members-votes) |
| `backend member remove-avatar --username <name>` | Removes a **Member's** **Avatar** and deletes its object |
| `backend member unblock --username <name>` | Lifts a **Member's** block |
| `backend login unblock --email <address>` | Lifts the block of a **Login** [whose **Member** left the site](#when-a-blocked-member-leaves-the-site) |

A **Report** of personal data is the one with a legal clock, from Ecuador's data protection law: hide the **Problem** within 3 working days, and answer the person within 10, at the reply address their **Report** gave or by replying to their email.
The **Posting rules**, at `/normas`, promise both to anyone who finds their data on the site.

A database backup restored later loses the hides and blocks made after it was taken, and undoes the unhides and unblocks; the sections below say what to run again, and the leaves and the removals are applied again as [the restore](#restoring-a-database-backup) describes.

### A request to remove a Problem

A **Member** removes a **Problem** they posted themselves, from its page; once they have left the site, nothing they posted is theirs to remove, and they ask the **Operator** by email.
A request to remove one, from them or from a person whose data it holds, or a **Problem** that is plainly illegal, is answered in two steps:

1. Hide it at once, with `backend problem hide` and the reason the request gives, so it is out of view within [the legal clock](#moderation) while the request is checked.
   Hiding can be undone; removing cannot.
2. Once the request holds, remove it, in the production container:

   ```sh
   backend problem remove --number <n> --reason <category>
   ```

   The category is one of the four a hide takes.
   It removes any **Problem**, **Hidden** or shown, **posted by** a **Member** or by nobody, by the same use case as the "Sí, eliminar" button ([ADR 0022](adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)).

The **Problem** is **Removed**: its row, with its title, description and **Place**, is deleted, and its **Votes** and its **Reports** with it, in one transaction.
Read its **Reports** with `backend report list` first when they are still needed: afterwards only the emails they sent are left.
It cannot be taken back, and the command asks for no confirmation: check the number before pressing Enter.
What stays is a record with no content: the number, that it was a **Problem**, when it was posted, when it was removed, the reason category given, and, when it was **Hidden**, the date and reason category of the hide, never its note.
The record also names the **Member** it was posted by, so the removal still counts toward their posting caps, until 24 hours after it was posted; the hourly cleanup then clears that, leaving the site clears it at once, and a **Problem** posted longer ago than that is recorded with no poster at all.
The number is never given again, and its address answers the same `404` as a number never given ([ADR 0018](adr/0018-a-posts-address-is-a-number-with-a-decorative-slug.md)).

The command's log line is its output: the number, the reason and how many **Votes** and **Reports** went with it, never the text.
It exits with a failure that says so when no **Problem** has the number, or when the **Problem** is already **Removed**, and then changes nothing; a number or a category it cannot read is refused before it connects to the database.

A database backup restored later brings back the **Problems** removed after it was taken; [the restore](#restoring-a-database-backup) removes them again.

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

It prints each **Report** received since the start of that day in UTC, oldest first: when it was received, the **Problem's** number, the reason, the reply address and the text.
A date written any other way is refused before the command connects to the database.
The hourly cleanup clears a **Report's** client 24 hours after it was received and deletes the **Report** after a year, so the list reaches back a year at most.
The **Reports** about a **Removed** **Problem** are deleted with it.

### When the site closes posting

The whole site takes 60 **Problems** an hour and 200 a day ([ADR 0019](adr/0019-posting-limits-are-counted-from-the-posts-and-have-no-per-client-cap.md)).
The **Problem** that reaches either cap is posted, logged as a warning and emailed to the **Operator**, "El sitio llegó a su límite de problemas"; then nobody can post until the window rolls over, while reading and **Reports** stay open.
The email is sent once per cap reached, and nothing is lost if it fails.
If the flood is abuse, hide what should not be there and block who posted it, as below.

### Hiding a Problem

A **Report** that holds is acted on by hiding the **Problem** it is about, with the number its email's link shows.
A **Report** of personal data runs against [the legal clock](#moderation).
Run this in the production container:

```sh
backend problem hide --number <n> --reason <category> [--note <text>]
```

The category is one of `personal-data`, `spam`, `offensive-or-illegal` and `other`, the reasons a **Report** gives.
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
Each command exits with a failure that says so when no **Problem** has the number, or when the **Problem** is already in that state, and then changes nothing; a number or a category it cannot read is refused before it connects to the database.
A database backup restored later loses the hides made after it was taken: hide those **Problems** again.
It also hides again the **Problems** shown again after it: unhide those again.

### Blocking a Member

A **Member** who abuses the site, such as by posting spam again after a hide, is stopped from writing by blocking them ([ADR 0020](adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)).
Run this in the production container:

```sh
backend member block --username <name> --reason <category> [--until <date>] [--hide-posts]
```

The category is one of `personal-data`, `spam`, `offensive-or-illegal` and `other`, the reasons a **Report** gives.
A block carries no note, so that nothing written about a person is kept.
It is recorded on every **Login** the **Member** has, and lasts a year, or until 00:00 UTC of the date given as `YYYY-MM-DD`, which must be a later day than today in UTC.
Blocking a **Blocked** **Member** again renews the block with the new reason and date; it is how a block is kept past its date.
The hourly cleanup lifts a block once its date has passed, and from that moment it stops nobody.

To clean up after a flood in one step, add `--hide-posts`: the same transaction hides every **Problem** the **Member** posted, with the block's category and no note.
A **Problem** already **Hidden** keeps its own reason, note and time.
Either the block and every hide are recorded, or nothing is.
A **Problem** the **Member** was posting at that very moment may still land shown, since the block does not wait for a post under way: hide it by its number.
Unblocking shows none of them again: [unhide](#hiding-a-problem) each one that deserves it, by its number.

The command logs the id the **Member** has, the reason and when the block lapses, never the **Username**; with `--hide-posts`, also how many **Problems** it hid, as `problems_hidden`.
A **Blocked** **Member** keeps their sessions, is still sent **Login codes**, and can still read, see their profile, accept a changed **Privacy notice**, send a **Report** and leave the site; nothing the site shows tells them they are **Blocked** until they try to write.

To lift a block that was a mistake:

```sh
backend member unblock --username <name>
```

The name is matched as the site matches one, so its capitals and accents do not matter.
Each command exits with a failure that says so when no **Member** has that **Username**, and `unblock` when the **Member** is not **Blocked**, and then changes nothing; a category or a date it cannot read is refused before it connects to the database.
A database backup restored later loses the blocks made after it was taken: block those **Members** again.
It also undoes the unblocks made after it, by **Username** or by address, since the backup still holds those blocks and re-applying a leave lists a **Blocked** **Login** again: run those unblocks again.

#### Removing a Blocked Member's Votes

A block stops a **Member** casting or withdrawing a **Vote**, but the **Votes** they already cast keep counting, so a block for something else does not rewrite the counts.
When the **Votes** themselves were the abuse, such as many **Members** pushing one **Problem** up "Más votados", block each of them first, then remove their **Votes**.
Each **Vote** records when it was cast, `votes.cast_at`, which nothing on the site shows: read it in the production database's SQL studio in Sevalla to see whether many arrived within a minute.
Then, for each **Member**:

```sh
backend member remove-votes --username <name>
```

It deletes every **Vote** of that **Member**, on every **Problem**, **Hidden** ones included, in one transaction, and the counts drop at once.
It refuses a **Member** who is not **Blocked**, with a failure that says to block them first with `backend member block`, and changes nothing, so a mistyped **Username** cannot erase an honest **Member's** **Votes**.
A block that has passed its date stops nobody, so the command refuses its **Member** too, even before the hourly cleanup lifts it.
It is a command of its own rather than an option of `member block`, as `--hide-posts` is: that the **Votes** were the abuse is often seen only after the block, and blocking again would renew it.
A **Blocked** **Member** who holds no **Votes** is answered that nothing changed, with success; no **Member** with that **Username** is a failure.
The name is matched as the site matches one, so its capitals and accents do not matter.
The command logs the id the **Member** has and how many **Votes** it removed, as `votes_removed`, never the **Username**.
Unblocking gives none of the **Votes** back; a **Member** who left the site while **Blocked** has none left to remove, since leaving erased them.
A database backup restored later brings back the **Votes** removed after it was taken: run the command again for each of those **Members**.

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

## A Member who asks by email to leave the site

A **Member** who can log in leaves the site themselves, from their profile page.
One who cannot, because they lost their mailbox, writes to the Operator, who runs this in the production container, whose environment already has what the command needs:

```sh
backend member leave --username <name>
```

It runs the same erasure as the "Sí, dejar el sitio" button ([ADR 0017](adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md)), all of it or nothing, and logs the id the Member had.
The name is matched as the site matches one, so its capitals and accents do not matter.
When no Member has that Username it changes nothing and exits with a failure.

Record the request in the Operator's log with the date received, the right asked for, the date answered, the outcome and that id; never the email address or the Username.

## Restoring a database backup

A backup holds every **Member** who left the site after it was taken, as they were before they left, and every **Problem** removed after it was taken, as it was before it was removed.
Restoring it must bring back neither ([ADR 0017](adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md), [ADR 0022](adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md)), so every leave and every removal is applied again afterwards.
The restored database cannot say which those are: its own records of departures and removals are as old as the backup.
Both lists are therefore saved from the database that is about to be replaced: save both, restore, apply the leaves again, then apply the removals again.

Every command below runs in the production container, like the one above.

1. Save the departures list; this step and the next are the last things done before the restore:

   ```sh
   backend member departures
   ```

   It prints one line per departure that still holds the id the Member had: the id, a space, and when they left.
   Copy the output to a file outside the database and outside the container, which a restart empties.
   The logs share that output, so check that every line of the file is an id and a time and remove any that is not.
   A Member who leaves between this step and the restore is not in the list, and the restore brings them back.
   An empty output means nobody left in the last 8 days, and then steps 5 and 6 have nothing to do.
2. Save the removals list, from the day the backup was taken or any day before it:

   ```sh
   backend problem removals --since <YYYY-MM-DD>
   ```

   It prints one line per **Problem** removed since the start of that day in UTC, earliest first: its number, a space, when it was removed, and, when a maintainer removed it, a space and the reason category.
   It logs nothing when it succeeds, so the output is the list alone; copy it to a second file, as for the departures.
   The records of removals are never deleted, so a day before the backup only lists more: a removal the backup already holds is skipped in step 7.
   The list holds no **Member** and no text.
   A **Problem** removed between this step and the restore is not in the list, and the restore brings it back: remove it again with `backend problem remove`.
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
   The log line says how many departures were listed and how many Members were erased again.
   A line that is not an id and a time stops the command before it changes anything, and the error names the line.
   Until it has run, a Member the backup brought back can use the site again with the sessions it also brought back.
6. Run step 5 a second time and check that it reports no Member erased again.
   Running it twice changes nothing more, so it is also what to do when the first run failed half way.
7. Apply the removals again, after the leaves, so that no record written again names a **Member** who left:

   ```sh
   backend problem reapply-removals < removals.txt
   ```

   It is fed as step 5 is, Ctrl-D included.
   First it keeps every number up to the highest listed taken, so a new **Problem** cannot be given a **Removed** one's number.
   Then each listed **Problem** the backup brought back is erased again, as `backend problem remove` erases one, with its **Votes** and **Reports**, and its record is written with the listed date and reason; a number the restored database already records as **Removed** is skipped, and so is one it does not hold, as "What this cannot repair" below says.
   The log line says how many removals were listed and how many **Problems** were removed again.
   A line it cannot read stops the command before it changes anything, and the error names the line.
8. Run step 7 a second time and check that it reports no **Problem** removed again.
   Running it twice changes nothing more, so it is also what to do when the first run failed half way.
9. Delete both saved lists: the departures list holds the ids of people who left.

What this cannot repair:

- If the database could not be read before the restore, there are no lists.
  Write the departures list by hand from the Operator's log of emailed requests, one line per request to leave, as `<Member id> <time>` with the time in RFC 3339, such as `2026-12-10T15:04:05Z`.
  List no leave older than 8 days: the backup already holds it, and its departure, which has forgotten the id, would be recorded a second time.
  A leave made with the "Sí, dejar el sitio" button since the backup is then not applied again, and the Member is back until they leave once more.
  Likewise, a removal made since the backup is then not applied again: remove again with `backend problem remove` each one the Operator knows of, such as those answering an emailed request.
- A Member who both joined and left after the backup has their departure recorded again, but not their **Username** retired again: the list holds no names.
- A departure forgets its Member id after 8 days, a day more than the 7 days Sevalla keeps a backup.
  Keeping backups longer means lengthening that window first.
- A **Problem** both posted and removed after the backup is not in the restored database, so step 7 writes no record for it: the list does not say when it was posted.
  Its number stays taken, but it no longer counts toward its poster's posting caps, and `backend problem remove` then answers that no **Problem** has its number rather than that it is already **Removed**.
- A **Problem** posted after the backup and never removed is lost with the restore, and its number can be given again.

## Adding a maintainer

The path is in [CONTRIBUTING](../CONTRIBUTING.md#the-path-to-maintainer).
Once agreed:

- Add the person to the `@redplanettribe/maintainers` team, which CODEOWNERS names for every path, so no CODEOWNERS change is needed.
- Merge the pull request that adds them to CONTRIBUTING's Maintainers list.
- Share the Namecheap access above if they should be able to recover the domain.

With a second maintainer, the review rules CONTRIBUTING describes take effect: split the `main` ruleset into the checks ruleset and a review ruleset requiring one code-owner approval with stale approvals dismissed, and give the Renovate App a bypass on the review ruleset so its automerges still land.
