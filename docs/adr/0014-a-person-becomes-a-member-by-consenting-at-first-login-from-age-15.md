# A person becomes a Member by consenting at first login, from age 15

Ecuador's data protection law applies to the site in full, and consent is the only lawful basis that certainly fits storing a **Member**'s login identifier and publishing their username ([research](https://github.com/redplanettribe/problem_repo/issues/105)).
So consent is the basis for everything, and a person becomes a Member at one moment: on the first-login screen where they pick their username, by ticking two unticked boxes, one stating they are 15 or older and one accepting the **Privacy notice** and that their username is shown publicly next to what they post.
The login screen itself only informs, with a short notice and a link to `/privacidad`; nothing is stored as a Member until both boxes are ticked, and a person who refuses or leaves is discarded.
15 is the age at which the law lets a person consent without a legal representative, so the rule keeps the site open to secondary-school students without a parental-consent flow.

## Considered Options

- **Contract as the basis for the login data**: whether accepting a free site's terms is a contract is unsettled, and Members aged 15 to 17 would need consent anyway.
- **A consent box on the login screen**: a returning Member cannot be told apart before logging in, so everyone would tick it on every login.
- **18 and over**: shuts out the secondary-school students the community includes, for no legal gain.
- **Any age, with a legal representative's consent under 15**: the law prescribes no way to verify a representative, and serving children pulls the site towards the large-scale and data protection officer triggers for minors' data.
- **One box for age and consent**: a statement of fact and an act of will in one tick are harder to prove separately.

## Consequences

- Age is declared, not verified; the law prescribes no method.
- Amended when the site opened for posting ([issue #165](https://github.com/redplanettribe/problem_repo/issues/165)): consent is still the basis for everything a Member does, and the second box now also says that what they post and their **Public page** are public.
  Two things rest on something else, because the person is not, or is no longer, a Member.
  Someone who sends a **Report** consents by sending the form, under a short notice on it and with no box.
  The list that keeps a **Login** **Blocked** after its Member has left ([ADR 0020](0020-a-block-follows-the-login-and-outlives-leaving-the-site.md)) rests on the Operator's legitimate interest in protecting the site and the people who use it from repeated abuse, since consent ends with leaving; contract stays rejected, so the **Posting rules** are never something a Member accepts.
- Each Member records when they consented and to which consent version.
  A material change to the Privacy notice (a new purpose, kind of data or recipient) bumps the version, and a Member on an older one sees the consent screen again on their next visit; declining leads to leaving.
  Amended 2026-12-28, by [issue #470](https://github.com/redplanettribe/problem_repo/issues/470): one bump, to version 3, covers **Comments**, **Mentions** and **Notifications** together, and goes out with the first spec that ships **Comments**.
  A **Mention** is a new use of the Username, by someone else, so a changed notice alone would not do; a bump per spec would stop every Member twice in a short time.
  Naming a feature before it exists, as version 2 did with **Votes** and **Images**, is allowed only once how it works is decided, and the notice says which parts have not arrived yet.
  Taking that line out when they arrive is a wording fix; shipping them with a new purpose, kind of data or recipient the notice did not describe bumps the version again.
  From version 3 the second box also says that the Member's Comments are public and that other Members can mention them.
  Version 3 does not go out while the notice still lacks the Operator's legal address and telephone number, since every Member is asked to accept it.
- Withdrawing consent must be as easy as giving it, so leaving the site is self-service in the same spec, and it erases the Member's identifier, username and consent record; [ADR 0017](0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) decides how, and keeps the username's folded form.
- Every processor of Member data, Sevalla and the email sender, is named in the Privacy notice with the country where the data sits.
  Amended when the site opened for posting ([issue #165](https://github.com/redplanettribe/problem_repo/issues/165)): two more are named, Cloudflare R2, which holds the **Images** and **Avatars** through Sevalla, and Private Mail, the mailbox that receives the **Reports** and the messages written to the Operator.
- The Privacy notice names Red Planet Tribe as the Operator, with its legal address, its telephone number and `privacidad@redplanettribe.org`; access, rectification and portability are asked for at that address and answered by hand within 10 working days.
  Amended 2026-12-12: the address is `privacy@redplanettribe.org`, the Operator's real mailbox; `privacidad@` was never one, so the notice and the **Reports** pointed at an address nobody read.
  Amended 2026-12-28: the address the site gives is `info@redplanettribe.org`, and the notice also names a contact person, Pedro Díaz, with the telephone number ([issue #473](https://github.com/redplanettribe/problem_repo/issues/473)); the **Reports** still go to `privacy@redplanettribe.org`.
- The duties that are not code form a pre-launch checklist the Operator owns: filling in the Operator's details in the Privacy notice, registering the processing in the Registro Nacional if it accepts registrations, a one-page record of processing activities, a risk analysis with the authority's guide, checking Sevalla's, the email sender's and Private Mail's processing addenda, a breach procedure (the authority within 5 working days, Members within 3), and a consultation on the "gran escala" score, whose answer launch does not wait for.
  There is no feature flag, and every merge deploys ([ADR 0008](0008-every-merge-to-main-deploys-the-tested-tree.md)), so the checklist and the SES production access request ([ADR 0016](0016-login-codes-sent-through-ses-from-a-dedicated-aws-account.md)) block every ticket that mounts a login route, in the API or on the site; work that mounts none can start at once ([issue #117](https://github.com/redplanettribe/problem_repo/issues/117)).
- Added 2026-12-28, by [issue #470](https://github.com/redplanettribe/problem_repo/issues/470): before the first **Comments** spec ships, the Operator asks a lawyer three questions, and shipping does not wait for the answers: whether a Comment kept without its Username is anonymised; whether a retired Username left as plain text in another Member's Comment must be erased without a request; and whether consent needs a separate switch for being mentioned or notified.
  A Comment left by a departed Member keeps no link to them, so an answer against the first could be applied only to those who leave afterwards.
