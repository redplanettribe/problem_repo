# Research: what Ecuador's data protection law requires of Comments, Mentions and on-site notices

This is research, not legal advice: it reports what the legal texts say and where they are silent, and a lawyer admitted in Ecuador should confirm anything the project relies on.
It surfaces facts and options and makes no choice.

Question: [#461](https://github.com/redplanettribe/problem_repo/issues/461), part of the map [#460](https://github.com/redplanettribe/problem_repo/issues/460).
Researched on 2026-12-28 against primary sources: the Ley Orgánica de Protección de Datos Personales (LOPDP), its Reglamento General (RGLOPDP), and the resolutions, guides and absolved consultations published by the Superintendencia de Protección de Datos Personales (SPDP) on `spdp.gob.ec`.
The GDPR is quoted only as an analogy, always labelled **Analogy (GDPR)**; it is not law in Ecuador.

It builds on two earlier notes and does not repeat them:

- [`ecuador-data-protection.md`][prior-1] (branch `research/ecuador-data-protection`): the lawful basis, the 17 items of the **Privacy notice**, the rights and their deadlines, minors.
- [`ecuador-member-posted-content.md`][prior-2] (branch `research/member-posted-content`): liability for what a **Member** posts, what a **Report** obliges, other people's data in **Posts**, blocking.

The decisions already taken from them are in [ADR 0014](../adr/0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md), [ADR 0017](../adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md), [ADR 0020](../adr/0020-a-block-follows-the-login-and-outlives-leaving-the-site.md), [ADR 0021](../adr/0021-a-members-public-page-lives-at-their-folded-username-and-is-not-indexed.md) and [ADR 0022](../adr/0022-removing-a-post-erases-it-and-leaves-a-record-with-no-content.md).

Conventions, as in the earlier notes:

- "Art. 8 LOPDP" is the law, "art. 60 RGLOPDP" the regulation, "Res. 0030" is SPDP resolution `SPDP-SPD-2025-0030-R`; the sources are listed [at the end](#sources).
- **Unverified** marks what could not be confirmed from a primary source.
- **Reading** marks this note's own application of a text to the site, not something a source says in those words.
- **Silent** marks a point on which no text read says anything.
- A "término" is rendered as working days and a "plazo" as calendar days.

The words **Comment**, **Reply** and **Mention** are used as the map defines them.
The notice that tells a **Member** they were answered or mentioned has no name yet; this note calls it "the on-site notice", which is not the **Privacy notice**.

The facts assumed about the feature, from the map: a **Comment** is free text under one **Problem** or **Solution**, shown with its **Member's** **Username**, readable by anyone; a **Reply** answers a **Comment**; a **Mention** names a **Member** in a **Comment**; a **Member** learns of a **Reply** or a **Mention** on the site only, never by email; a **Member** can edit and remove their own **Comment**; a **Report** form sits on each **Comment**.

## Summary

| Question | What the texts say | Where they are silent or unclear |
|---|---|---|
| New consent version, or only a changed **Privacy notice**? | Consent must be specific to the "medios y fines" and cover every purpose (art. 8 LOPDP); data may not be used for a purpose other than the one it was collected for without a basis, unless the new purpose is compatible (art. 10 letter d). The **Privacy notice** must be changed in any case (art. 12). | The law has no "consent version" and never says when consent must be asked again. Whether **Comments**, **Mentions** and the on-site notice are new purposes or more of the same one is a judgement; the site's own rule (ADR 0014) and its own promise in the **Privacy notice** point to a new version. |
| A departed **Member's** own **Comments** | Withdrawal of consent gives a right to elimination (art. 15 numeral 6); elimination or making the data unrecognisable both satisfy it (art. 15); anonymised data is outside the law only while nobody can be identified (art. 2 letter c), and anonymisation must be exhaustive (art. 8 of Res. 0030). | Whether a conversational text kept without its name is anonymised. Nothing addresses threads, **Replies** or forums. |
| A **Mention** of their **Username** in another **Member's** text | A **Username** is personal data while it identifies someone directly or indirectly (art. 4). No text exempts a name because it sits in someone else's text. Elimination has exceptions for third parties' rights and for freedom of expression (art. 18 numerals 5 and 7). | Whether a retired **Username** still identifies anyone, which depends on the name itself; whether the exceptions cover leaving it in place by default. |
| Does a **Report** about a **Comment** start the same clock? | Yes, and under the same condition: the deadlines belong to a person's request about their own personal data (10 working days, art. 62 LOPDP; 3 working days to suspend, art. 16 of Res. 0030), and neither text distinguishes kinds of content. Any other **Report** has no statutory deadline. | Nothing new. Suspension presupposes that a **Comment** can be **Hidden**. |
| A public list of a **Member's** **Comments** on their **Public page** | Nothing forbids it. It is a new way of disseminating the data, so it belongs in the consent text (art. 8) and the **Privacy notice** (art. 12); by default data must not be reachable by an indefinite number of people "de forma automatizada" (art. 60 RGLOPDP). | Whether such a list is what art. 60 RGLOPDP aims at; whether it comes close to "elaboración de perfiles". ADR 0021's decisions are not contradicted by any text, but the list enlarges the risk that ADR names. |

## 1. What was read for this note

- **LOPDP**: arts. 2, 4, 8, 10, 12, 14, 15, 16, 18, 19, 39 and 62, in the transcription used by the earlier notes ([LOPDP][lopdp-text]).
- **RGLOPDP**: arts. 5, 6, 8, 9, 11, 15, 16 and 60, in the transcription used by the earlier notes ([RGLOPDP][rglopdp-text]).
- **Res. 0030**, pseudonymisation, anonymisation, blocking, suspension and elimination, read in full ([Res. 0030][res-0030]).
- **Res. 2026-0003**, family or domestic activities, arts. 3 and 4 ([Res. 2026-0003][res-2026-0003]).
- **Res. 2026-0051**, portability, arts. 3, 4 and 8 ([Res. 2026-0051][res-2026-0051]).
- **The SPDP's guide on data protection by design and by default**, annexed to Res. `SPDP-SPD-2025-0040-R` ([design guide][guia-diseno]).
- **The SPDP's resolutions index**, read on 2026-12-28 to look for norms issued since the earlier notes ([resolutions][spdp-res]).
- **One absolved consultation** on anonymisation, [Oficio SPDP-IGRD-2026-585-O][cons-585].
  The SPDP's page presents it as "orientación institucional", and the first note found that these consultations describe themselves as non-binding technical opinions.

What the search for new norms found:

- The index lists no SPDP norm on consent, on the contents or changes of a privacy notice, on social networks, forums or content written by the people who use a site.
  The two norms on the index that the earlier notes did not list concern credit data (`SPDP-SPD-2026-0052-R`, 25 November 2026) and health data (`SPDP-SPD-2026-0055-R`, 9 December 2026); neither was read.
- The 47 absolved consultations published for 2025 and 2026 were fetched and searched by keyword, not read in full.
  None contains "red social", "foro", "comentario", "plataforma digital", "nombre de usuario", "nuevo consentimiento" or "libertad de expresión".
  **Reading**: the SPDP has not published an opinion on any of the four questions.
- The technical guide on pseudonymisation, anonymisation, blocking, suspension and elimination that Res. 0030 ordered within six months of its publication (its Disposición General) is not on the SPDP's guides page, which lists only the risk guide and the design guide ([guides][spdp-guias]).

Caveats:

- Res. 0030 was read again in the copy hosted by a legal publisher; the SPDP's index now lists it, but its link did not return a PDF on 2026-12-28.
- **Unverified**: the SPDP's regulatory plan for 2027 (`SPDP-SPD-2026-0053-R`) was not read, so a planned norm on any of these subjects would not have been seen.
- **Unverified**: the European Data Protection Board's guidelines on consent could not be retrieved, so the analogies below quote only the GDPR's own text ([GDPR][gdpr]).
- The caveats of the earlier notes on the texts of the LOPDP and the RGLOPDP still hold.

## 2. A new consent version, or only a changed Privacy notice?

### What the texts say

- Consent is valid when it is, among other things, "Específica, en cuanto a la determinación concreta de los medios y fines del tratamiento" and "Inequívoca, de manera que no presente dudas sobre el alcance de la autorización otorgada por el titular" (art. 8 numerals 2 and 4 LOPDP).
- "Cuando se pretenda fundar el tratamiento de los datos en el consentimiento del afectado para una pluralidad de finalidades será preciso que conste que dicho consentimiento se otorga para todas ellas" (art. 8 LOPDP, last paragraph).
- Purposes must be "determinadas, explícitas, legítimas y comunicadas al titular; no podrán tratarse datos personales con fines distintos para los cuales fueron recopilados, a menos que concurra una de las causales que habiliten un nuevo tratamiento" (art. 10 letter d LOPDP).
- The same letter then allows a different purpose "cuando sea compatible con los fines de su recogida inicial", weighing "el contexto en el que se recogieron los datos, la información facilitada al titular en ese proceso y, en particular, las expectativas razonables del titular", the nature of the data, the consequences and the safeguards (art. 10 letter d, second paragraph).
- The titular must be told the purposes, the types of processing, the retention period, the origin of data not obtained from them, and "otras finalidades y tratamientos ulteriores" (art. 12 numerals 1, 3, 4, 6 and 7 LOPDP).
- The Operator must be able to prove the consent it relies on (art. 5 RGLOPDP).
- A titular may revoke consent "para uno o varios fines específicos" and then has the right to elimination for those purposes (art. 15 numeral 6 LOPDP).
- In doubt, the rules are applied "en el sentido más favorable al titular" (art. 10 letter l LOPDP).

### Where the texts are silent

- **Silent**: neither the LOPDP, the RGLOPDP nor any SPDP norm read has the notion of a consent version, or says when a responsable must ask again for a consent it already holds.
  The duty to ask again is derived from the rules above: consent covers the purposes and means it named, and nothing more.
- **Silent**: no text says whether a new feature on the same site is a new purpose.
- **Unclear**: whether the compatibility test of art. 10 letter d can stretch a consent.
  Its first paragraph asks for a basis for any different purpose; its second allows compatible ones without saying which basis they rest on.
  **Analogy (GDPR)**: the European text closes that door, since its compatibility test applies only where the new processing "is not based on the data subject's consent" (art. 6(4) [GDPR][gdpr]), and "When the processing has multiple purposes, consent should be given for all of them" (recital 32).
  The LOPDP's text does not carry that exclusion.

### What the site has already bound itself to

These are facts about the site, not about the law, and they weigh as much as the law here.

- ADR 0014: "A material change to the Privacy notice (a new purpose, kind of data or recipient) bumps the version, and a Member on an older one sees the consent screen again".
- The **Privacy notice** in force, under "Otros usos": "Si algún día queremos usar tus datos para algo nuevo, cambiaremos este aviso y te pediremos que lo aceptes otra vez antes de seguir."
- The consent a **Member** gives today, version 2: "Mi nombre de usuario, lo que publique y mi página pública son visibles para cualquier persona."
- The **Privacy notice** defines "Lo que publicas" as "problemas, soluciones y fotos", and gives the **Username** two purposes: "para mostrar públicamente quién publicó cada cosa y para darte una página pública con lo que publicaste".
- It also says "No tomamos decisiones automatizadas sobre ti ni elaboramos perfiles" and, of a **Vote**, "Solo se muestra el total".

### Reading: each piece against those rules

| Piece | New purpose? | New kind of data? | New recipient? |
|---|---|---|---|
| A **Comment** and a **Reply** | Arguably not: publishing what a **Member** writes under their **Username** is the purpose already consented to | Yes against the **Privacy notice**, which lists what is published; the consent sentence's "lo que publique" is wide enough to read either way | No |
| A **Vote** on a **Comment** | No, if only the total is shown | No | No |
| A **Mention** | Yes: the **Username** is used to be named by others and to be told about it, which is neither of its two stated purposes | Yes: data about one **Member** supplied by another (art. 12 numeral 6, origin) | No; a **Mention** is public, as the **Comment** is |
| The on-site notice | Yes: telling a **Member** what others did | Yes: a stored record, for each **Member**, of who answered or mentioned them, and possibly whether they have seen it | No: only the **Member** sees it, so it is not a "comunicación" (art. 4 LOPDP) |

- The **Privacy notice** must change whichever option is taken: purposes, types of processing, retention of **Comments** and of on-site notices, what happens to both when a **Member** leaves the site, and the origin of a **Mention** (art. 12 LOPDP).
- When data is not obtained from the titular, they are informed "dentro de los siguientes treinta (30) días o al momento de la primera comunicación" (art. 12 LOPDP).
  **Reading**: for a **Mention** of a **Member**, a **Privacy notice** that describes **Mentions**, plus the on-site notice itself, is how that is met; for a person who is not a **Member** and is named in a **Comment**, nothing changes from what the earlier note found for **Posts**.
- No new processor appears as long as **Comments** live in the same database and nothing is emailed.
  Telling a **Member** by email would use the email address for a new purpose; the map already puts it out of scope.

### Options

1. **A new consent version (3) with the first spec that ships, naming Comments, Mentions and the on-site notice together.**
   Follows ADR 0014's rule and the promise under "Otros usos"; every **Member** sees the consent screen once.
   It asks consent for **Mentions** and the on-site notice before they exist if they ship later, which sits uneasily with "específica" and "informada" unless the text describes them concretely.
2. **A new consent version with each spec that adds a purpose.**
   Each consent matches what exists; **Members** may see the consent screen two or three times in a short period.
3. **A changed Privacy notice only, with no new version.**
   Rests on reading **Comments** as "lo que publique" and on the compatibility paragraph of art. 10 letter d.
   It is hardest to defend for **Mentions** and the on-site notice, contradicts ADR 0014's rule as written and the promise under "Otros usos", and would need that ADR amended and said so.
4. **A new version for Mentions and the on-site notice, and only a changed notice for Comments.**
   Follows the table above; it depends on the reading that a **Comment** is not a new kind of data, which the **Privacy notice's** own list contradicts.
5. **With any of the above, a switch by which a Member turns off being mentioned or being told.**
   Art. 15 numeral 6 LOPDP recognises revoking consent for one purpose among several; today the only way to revoke is leaving the site.
   **Silent**: no text requires separate switches.
   **Analogy (GDPR)**: "Consent is presumed not to be freely given if it does not allow separate consent to be given to different personal data processing operations despite it being appropriate in the individual case" (recital 43 [GDPR][gdpr]).

## 3. Leaving the site: the Member's own Comments

### What the texts say

- Revoking consent gives the right to elimination (art. 15 numeral 6 LOPDP), and the Operator must stop processing within 3 working days (art. 18 of [Res. 0030][res-0030]) and eliminate within 15 days (art. 15 LOPDP).
- The duty is met by "métodos y técnicas orientadas a eliminar, hacer ilegible, o dejar irreconocibles de forma definitiva y segura los datos personales" (art. 15 LOPDP); once a purpose is fulfilled the choice is "eliminación, bloqueo o anonimización" (art. 9 RGLOPDP).
- Anonymised data is outside the law "en tanto no sea posible identificar a su titular. Tan pronto los datos dejen de estar disociados o de ser anónimos, su tratamiento estará sujeto al cumplimiento de las obligaciones de esta ley" (art. 2 letter c LOPDP).
- Anonymisation is the "medida de seguridad técnica dirigida a impedir la identificación o reidentificación de una persona natural, sin esfuerzos desproporcionados" (art. 3.1 of [Res. 0030][res-0030]), and it "deberá ser exhaustiva considerando todos los atributos que, directa o indirectamente, podrían llevar a la reidentificación, incluso al combinarse con otra información" (art. 8).
- The SPDP's opinion in a 2026 consultation: anonymisation "exige alcanzar un resultado de protección frente a la identificación o reidentificación", and "La sola aplicación de una técnica de transformación u ocultamiento de identificadores no determina necesariamente que se haya alcanzado dicho resultado"; its effectiveness is judged "sobre el conjunto de información, considerando también la posibilidad de identificación indirecta mediante la combinación de variables" ([Oficio SPDP-IGRD-2026-585-O][cons-585]).
  That consultation concerned health statistics, not a website.
- Elimination does not proceed, among other cases, when third parties' rights or legitimate interests would be harmed "y ello sea acreditado por el responsable de la base de datos al momento de dar respuesta al titular", or when the data is needed "para ejercer el derecho a la libertad de expresión y opinión" (art. 18 numerals 5 and 7 LOPDP).
- When elimination is granted on request, the titular receives a document confirming it (art. 20 of [Res. 0030][res-0030]).

### Where the texts are silent

- **Silent**: nothing read speaks of threads, **Replies**, forums or what happens to a conversation when one participant leaves.
- **Silent**: nothing says whether removing the name from a text is enough; the test is the result, whether the person can still be identified.
- **Unclear**: whose freedom of expression art. 18 numeral 7 protects when the text is the departing person's own; no text or opinion read applies it.

### Reading: how a Comment differs from a Post

ADR 0017 keeps a departed **Member's** **Posts** "without their name" and relies on art. 2 letter c.
The same reasoning extends to **Comments** only as far as the result holds:

- A **Comment** is conversational and more often in the first person than a **Problem**, so its text is more likely to identify its writer by itself.
- Other **Members** address the writer in their **Replies** ("gracias, Anual") and in **Mentions**, which the Operator does not control and which survive the writer leaving (section 4).
- A **Member** will usually have many more **Comments** than **Posts**; ADR 0017 already rejected keeping a departed **Member's** texts grouped because "grouped texts can identify the person again".
  Within one thread, several **Comments** shown as written by "alguien que dejó el sitio" stay ungrouped only if nothing shows that they share a writer.
- ADR 0017 tells a **Member** who wants a **Post** gone to remove it before leaving.
  The map already lets a **Member** remove their own **Comment**; with many **Comments** that is only practical if the **Member** can find them and remove them together.

### Options

1. **Keep the Comments without the name, as Posts are kept.**
   One rule for everything a **Member** wrote; threads stay readable.
   Rests on the anonymisation being effective, which is weaker for **Comments** than for **Posts**, and on removing a **Comment** on request afterwards, when the Operator can no longer verify who wrote it.
2. **Erase the Member's Comments when they leave.**
   Nothing to argue about under art. 15; it matches "borramos tus datos en el momento" in the **Privacy notice**.
   **Replies** to an erased **Comment** lose what they answered: they either stay under a placeholder with no content, as ADR 0022 leaves a record of a **Removed** **Post**, or go with it, which erases other **Members'** texts.
3. **Ask the Member on the leaving page: keep them without my name, or erase them.**
   The **Member** decides about their own text; the page and the use case carry one more branch.
4. **Keep them, and give the Member a list of their Comments from which to remove them before leaving.**
   The rule ADR 0017 already states for **Posts**; it depends on the list existing (section 6) and on the leaving page saying so.

Whichever is chosen, the **Privacy notice** states it (art. 12 numeral 4), a **Vote** the departing **Member** cast on a **Comment** falls under ADR 0017's rule for **Votes**, and the backup rule of ADR 0017 extends to whatever is erased.

## 4. Leaving the site: a Mention of the Username in another Member's text

### What the texts say

- Personal data is data "que identifica o hace identificable a una persona natural, directa o indirectamente" (art. 4 LOPDP).
  The first note found that a **Username** is personal data.
- No text read removes that character because the data sits inside another person's text, or because the person it names is no longer a **Member**: the titular is the "persona natural cuyos datos son objeto de tratamiento" (art. 4 LOPDP).
- The Operator is a responsable for what it stores and publishes, including other people's data inside a **Member's** text (the second note, section 4).
- The elimination right and its exceptions are those of section 3: third parties' rights shown in the reply, and freedom of expression (art. 18 numerals 5 and 7 LOPDP).
- Rectification must be passed on: the responsable "deberá informar al destinatario de los datos, de ser el caso, sobre la rectificación, a fin de que lo actualice" (art. 14 LOPDP).
- By design, the Operator must take the risks of a processing into account "en las primeras fases de concepción y diseño" (art. 39 LOPDP).

### Is a retired Username in someone else's Comment still personal data?

- **Silent**: no text or SPDP opinion read answers this.
- **Reading**: it depends on the name, and the Operator cannot tell which case it is.
  - A **Username** that is the person's real name, or a handle they use elsewhere, identifies them with or without membership, "incluso al combinarse con otra información" (art. 8 of [Res. 0030][res-0030]).
    Left in a **Comment**, it is still personal data.
  - A **Username** invented for this site and used nowhere else stops pointing to anyone once the **Member** row, the **Logins** and the **Public page** are gone, except for readers who knew who was behind it.
- ADR 0017 keeps the folded **Username** in a list "with no id, no date and no link", and the **Privacy notice** says "conservamos tu nombre de usuario, sin ningún vínculo contigo".
  **Reading**: a **Mention** is not that.
  It keeps the name as typed, dated, inside a conversation that says something to or about the person, which is a link of the kind the list was designed not to have.
- The same already holds for a **Username** typed by hand into a **Problem**, a **Solution** or a **Comment** without any **Mention**: the Operator cannot detect it, and it is handled as other people's data in a **Post** is, on request (the second note, section 4).
  What a **Mention** adds is that the site knows exactly where the name is and whom it names, so not acting is a choice rather than an impossibility.

### Reading: what else follows

- An on-site notice that names a departed **Member** ("Anual te respondió") is the departed **Member's** data in another **Member's** private list; ADR 0017's rule that what they posted stays "without their name" reaches it.
- The departed **Member's** own on-site notices are theirs alone and have no reason to outlive them (art. 15 LOPDP).
- When the Operator renames a **Username** because it is offensive or impersonates someone, ADR 0021 wants the old name to stop working.
  A **Mention** that stores the name as text keeps the old name on the site; one that stores a reference to the **Member** follows the rename, which is also what art. 14 LOPDP asks of rectified data.

### Options

1. **Store a Mention as a reference to the Member and write the Username when the page is rendered; when the Member leaves, the Mention shows a neutral text and no link.**
   Detaches every **Mention** in the leaving transaction, as ADR 0017 does for **Posted by**, and follows a rename.
   It changes what another **Member's** **Comment** displays, by one word, and that **Comment** may still address the person in plain words around the **Mention**.
2. **Keep the Username as text in the Comment and only drop the link, removing it when the person asks.**
   Leaves other **Members'** texts untouched and leans on art. 18 numerals 5 and 7.
   The **Privacy notice** would have to stop saying that the **Username** is kept with no link to the person, a request after leaving comes from someone the Operator can no longer verify as the former **Member**, and an offensive **Username** that was renamed stays visible.
3. **Rewrite the stored text of every Comment that mentions the Member when they leave.**
   The same result as option 1 for readers, reached by editing other **Members'** rows; it does not help a rename unless repeated there.
4. **Remove every Comment that mentions the departing Member.**
   Erases the name with certainty and erases other **Members'** texts with it; art. 18 numeral 5 is the argument against.

Under every option, a **Username** typed without a **Mention** stays where it is until someone asks.

## 5. A Report about a Comment

### What the texts say

- The second note established that no text sets a deadline for acting on a **Report** as such, and that the deadlines belong to a person's request about their own personal data:
  10 working days to answer and execute (art. 62 LOPDP), and 3 working days to suspend when the person asks for suspension (art. 16 of [Res. 0030][res-0030]).
- Neither deadline depends on the kind of content.
  Art. 62 LOPDP covers any request "relacionadas con el ejercicio de sus derechos" before the responsable; "El derecho a la suspensión es aplicable a todos los tratamientos de datos personales" (art. 15 of [Res. 0030][res-0030]).
- Suspension is owed only in the cases of art. 19 LOPDP: the person contests the accuracy of the data, the processing is unlawful and they prefer limitation to elimination, the Operator no longer needs the data but they do for a claim, or they have opposed the processing and the opposition is being examined (art. 19 LOPDP; art. 16 of [Res. 0030][res-0030], "siempre y cuando se cumplan los supuestos establecidos en la LOPDP").
- Suspension is a "limitación temporal que, sin conllevar la eliminación de datos personales, restringe o impide al responsable" new processing (art. 3.8 of [Res. 0030][res-0030]), and elimination is "supresión definitiva" (art. 3.3).
- Every request and how it was handled is recorded (art. 15 RGLOPDP).

### Reading

- **A Report about a Comment starts the same clock as one about a Post, under the same condition and no other**: when it is a person's request about their own personal data.
  A **Report** about an insult, a falsehood or spam has no statutory deadline under either; the fault standard of the second note applies, and a **Report** is what gives the Operator knowledge.
- A **Member** who asks not to be named in another **Member's** **Comment**, by a **Mention** or in plain words, is making such a request about their own data, so it starts the clock.
- Meeting the 3 working days without erasing anything presupposes that a **Comment** can be **Hidden**.
  With only removal available, the Operator would have to erase another **Member's** text before deciding whether the request is founded, and nothing brings a **Removed** **Comment** back.
- ADR 0022 deletes a **Removed** **Post's** **Reports** because their text may quote what was erased; the same reason holds for a **Comment**.
  A **Reply** may quote the **Comment** it answers, so hiding or removing a **Comment** does not always take the data out of view.
- The notice on the **Report** form and the reporter's data are as the second note found; nothing in them depends on what is reported.

### Options

There is no legal choice here; the choices are operational and belong to the tickets on moderation:

1. **Hide first and decide afterwards, as for a Post**, which needs **Hidden** to exist for a **Comment**.
2. **Remove only**, which is simpler and makes every suspension an erasure.

## 6. A public list of a Member's Comments on their Public page

### What ADR 0021 settled

The **Public page** lives at the folded **Username**; it is `noindex` and absent from the sitemap; it answers a plain `404` from the moment the **Member** leaves; there is no directory of **Members**; and it shows "nothing about the Member beyond the Username and their Avatar" and what they posted.
The ADR's stated reason for not indexing is that "a page that groups one person's posts is the re-identification risk ADR 0017 names".

### What the texts say

- Showing data to the public is a "comunicación" (art. 4 LOPDP), which needs the titular's consent (art. 33 LOPDP), and consent is specific to the "medios y fines" (art. 8 numeral 2 LOPDP).
- "Mediante los respectivos ajustes, las medidas deben garantizar que por defecto, los datos no puedan ser accesibles a un número indefinido de personas de forma automatizada", an obligation that covers "la extensión del tratamiento" (art. 60 RGLOPDP); by default only the data needed for each purpose is processed (art. 39 LOPDP).
- "Elaboración de perfiles" is "todo tratamiento de datos personales que permite evaluar, analizar o predecir aspectos de una persona natural", such as "preferencias personales, intereses, fiabilidad" (art. 4 LOPDP), and the **Privacy notice** must state whether it exists (art. 12 numeral 17).
- The SPDP's design guide recommends, as the strategy "Separar", keeping apart the processing that can identify a person, because it is "óptimo para evitar el fácil perfilamiento de los titulares" ([design guide][guia-diseno], 2.1.3).
  The guide is a recommendation.
- Sensitive data may be processed only with explicit consent or when the titular "ha hecho manifiestamente públicos" the data (art. 26 LOPDP, in the second note).
- Portability and access cover what a **Member** provided, which will include their **Comments**; data about third parties inside them does not by itself defeat the request (arts. 3, 4 and 8 of [Res. 2026-0051][res-2026-0051]).

### Where the texts are silent

- **Silent**: nothing read regulates a page that gathers what one person wrote, and the SPDP has published no opinion on one.
- **Unclear**: what art. 60 RGLOPDP's "de forma automatizada" requires of a site whose whole purpose is to publish what **Members** write.
  **Analogy (GDPR)**: the European rule it mirrors reads "by default personal data are not made accessible without the individual's intervention to an indefinite number of natural persons" (art. 25(2) [GDPR][gdpr]); writing a public **Comment** after consenting to its being public is such an intervention, while a page that gathers them is a second dissemination the **Member** did not perform.
- **Unclear**: whether a list is "elaboración de perfiles".
  **Reading**: the Operator evaluates and predicts nothing by listing, so the sentence "no elaboramos perfiles" stays true; what the list does is make it easy for anyone else to do so.

### Reading: does it change what ADR 0021 settled?

- **No text contradicts any decision of ADR 0021**, and its decisions keep working for a list of **Comments**: the page stays unindexed, and it disappears when the **Member** leaves the site, which removes the grouping whatever section 3 decides about the **Comments** themselves.
- **It changes the ADR's premise in three ways.**
  - The ADR says the page shows nothing beyond the **Username**, the **Avatar** and the **Posts**; a list of **Comments** amends that line.
  - **Comments** reveal more about a person than **Posts** do: opinions, whom they talk to and when.
    A **Member** may also state something sensitive about themselves in passing, and a list gathers such statements in one place.
  - The consent text and the **Privacy notice** describe the **Public page** as holding "lo que publicaste", defined as **Problems**, **Solutions** and photographs; a list of **Comments** is outside that text, which bears on section 2.
- A **Comment** is already found through its **Post's** page, which is indexed; the list adds the grouping by person, not the visibility of any one **Comment**.

### Options

1. **No list.**
   ADR 0021 stands as written; a **Member** has no single place to find their own **Comments**, which options 3 and 4 of section 3 depend on.
2. **A private list, on the page only its Member sees.**
   Serves access and removal (arts. 13 and 15 LOPDP; the design guide's default of putting the mechanisms for the rights in place) with no new dissemination; needs no change to the consent text for the **Public page**.
3. **A public list on the Public page.**
   Amends ADR 0021's "nothing beyond" line; the consent text and the **Privacy notice** name it; the page's `noindex` and its `404` on leaving carry over unchanged.
4. **A public list that the Member switches on.**
   The closest fit to art. 60 RGLOPDP's default; one more setting, and one more thing the consent must describe.

## 7. Open points for a lawyer or an SPDP consultation

- Whether adding **Comments**, **Mentions** and the on-site notice to a site whose **Members** consented to publishing **Problems**, **Solutions** and photographs requires asking for consent again, or whether art. 10 letter d's compatibility paragraph can carry them (section 2).
- Whether a **Comment** kept without its **Username** after its **Member** leaves is anonymised in the sense of art. 2 letter c LOPDP and art. 8 of Res. 0030, given that other **Members'** **Replies** may still name the writer (section 3).
- Whether a retired **Username** left in another **Member's** **Comment** is personal data the Operator must eliminate on leaving, without a request, and whether art. 18 numerals 5 and 7 LOPDP allow leaving it by default (section 4).
- Whose freedom of expression art. 18 numeral 7 LOPDP protects (sections 3 and 4).
- What "de forma automatizada" in art. 60 RGLOPDP requires of a public page that gathers one **Member's** **Comments** (section 6).
- Whether separate switches for being mentioned or told are required for the consent to be free and specific (section 2).

The SPDP answers consultations ([absolved consultations][spdp-consultas]).
The regulation makes its answer binding on the one who asked only for doubts about designating a data protection officer (art. 53 RGLOPDP); for these points an answer would be an opinion.

## 8. What could not be verified, in one place

- That no SPDP norm on consent, privacy notices or content written by the people who use a site is planned for 2027; the regulatory plan was not read (section 1).
- The absolved consultations were searched by keyword only, except the one cited (section 1).
- The technical guide on anonymisation ordered by Res. 0030 was not found, so the SPDP's criteria for effective anonymisation are known only from arts. 3 and 8 of that resolution and one non-binding opinion (sections 1 and 3).
- The European Data Protection Board's guidance on consent, on anonymisation and on data protection by default was not read; the analogies rest on the GDPR's text alone (section 1).
- No decision of the SPDP or of an Ecuadorian court on a forum, a comment thread or a page of one person's writings was found; the search was not exhaustive.
- The caveats of the two earlier notes on the texts in force still hold, including the one on Res. 0030's copy.

## Sources

Primary legal texts:

- [Transcription of the LOPDP (Universidad de las Fuerzas Armadas ESPE)][lopdp-text].
- [Transcription of the RGLOPDP (ESPOL repository)][rglopdp-text].

Superintendencia de Protección de Datos Personales:

- [Res. SPDP-SPD-2025-0030-R, pseudonymisation, anonymisation, blocking, suspension and elimination (copy of the signed PDF hosted by Fiel Web)][res-0030].
- [Res. SPDP-SPD-2026-0003-R, family or domestic activities][res-2026-0003].
- [Res. SPDP-SPD-2026-0051-R, portability][res-2026-0051].
- [Guía de Protección de Datos Personales desde el Diseño y por Defecto, annexed to Res. SPDP-SPD-2025-0040-R][guia-diseno].
- [Oficio SPDP-IGRD-2026-585-O, anonymisation and dissociation of data communicated between public bodies][cons-585].
- [Resolutions index][spdp-res], [guides][spdp-guias], [absolved consultations][spdp-consultas].

Analogy only:

- [Regulation (EU) 2016/679, the GDPR (EUR-Lex)][gdpr]: recitals 32 and 43, arts. 6(4) and 25(2).

Earlier research:

- [`ecuador-data-protection.md` on the branch `research/ecuador-data-protection`][prior-1].
- [`ecuador-member-posted-content.md` on the branch `research/member-posted-content`][prior-2].

[prior-1]: https://github.com/redplanettribe/problem_repo/blob/research/ecuador-data-protection/docs/research/ecuador-data-protection.md
[prior-2]: https://github.com/redplanettribe/problem_repo/blob/research/member-posted-content/docs/research/ecuador-member-posted-content.md
[lopdp-text]: https://usgn.espe.edu.ec/wp-content/uploads/2025/06/LEY-ORGANICA-DE-PROTECCION-DE-DATOS-PERSONALES.pdf
[rglopdp-text]: https://www.dspace.espol.edu.ec/bitstream/123456789/58917/3/REGLAMENTO%20DE%20LA%20LEY%20ORG%C3%81NICA%20DE%20PROTECCI%C3%93N%20DE%20DATOS%20PERSONALES.pdf
[res-0030]: https://www.fielweb.com/App_Themes/InformacionInteres/RESOLUCI_N_N_SPDP_SPD_2025_0030_R_1754663847.pdf
[res-2026-0003]: https://www.spdp.gob.ec/wp-content/uploads/2026/08/03.01.01-SPSP-SPD-2026-0003-R-Norma-general-para-el-tratamiento-en-actividades-familiares-o-domesticas-signed.pdf
[res-2026-0051]: https://www.spdp.gob.ec/wp-content/uploads/2026/11/51.01.01-SPDP-SPD-2026-0051-Normativa-General-que-Regula-la-Forma-de-Portabilidad-de-Datos-Personales-signed.pdf
[guia-diseno]: https://www.spdp.gob.ec/wp-content/uploads/2026/11/40.02-Guia-de-Proteccion-de-Datos-Personales-desde-el-Diseno-y-por-Defecto.pdf
[cons-585]: https://www.spdp.gob.ec/docs/consultas-absueltas/2026-2/oficio-spdp-igrd-2026-585-o-2/
[spdp-res]: https://www.spdp.gob.ec/resoluciones/
[spdp-guias]: https://www.spdp.gob.ec/docs/guias/
[spdp-consultas]: https://www.spdp.gob.ec/docs/consultas-absueltas/
[gdpr]: https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:32016R0679
