# Research: what Ecuadorian law requires of a site that publishes what Members post and takes reports about it

This is research, not legal advice: it reports what the legal texts say and where they are unclear, and a lawyer admitted in Ecuador should confirm anything the project relies on.

Question: [#150](https://github.com/redplanettribe/problem_repo/issues/150), part of the map [#149](https://github.com/redplanettribe/problem_repo/issues/149).
Researched on 2026-12-11 against primary sources: the Constitution, the Ley Orgánica de Comunicación (LOC), the Código Orgánico Integral Penal (COIP), the Código Civil, the Código de la Niñez y Adolescencia (CONA), the Código Orgánico de la Economía Social de los Conocimientos (COESCCI), the Ley de Comercio Electrónico, the Ley Orgánica para el Fortalecimiento de la Ciberseguridad as published in the Registro Oficial, the Ley Orgánica de Protección de Datos Personales (LOPDP) and its Reglamento General (RGLOPDP), the resolutions of the Superintendencia de Protección de Datos Personales (SPDP), and one judgment of the Corte Constitucional.
It builds on the earlier note on data protection, [`ecuador-data-protection.md`][prior] (on the branch `research/ecuador-data-protection`), and does not repeat it: that note covers the lawful basis for a Member's own data, the 17 items of the Privacy notice, the rights and their deadlines, registration, breaches, hosting abroad and minors.
[ADR 0014](../adr/0014-a-person-becomes-a-member-by-consenting-at-first-login-from-age-15.md) and [ADR 0017](../adr/0017-leaving-the-site-erases-a-member-at-once-and-retires-their-username.md) record the decisions taken from it.
Law-firm summaries and news reports were used only to locate documents and are not cited as authority.

Each claim cites an article and a source; the sources are listed [at the end](#sources).
"Res. 0030" means SPDP resolution `SPDP-SPD-2025-0030-R`, and "Res. 2026-0003" means `SPDP-SPD-2026-0003-R`.
Items marked **Unverified** could not be confirmed from a primary source, or were read in a copy that may be out of date.
Items marked **Reading** are this note's own application of the text to the site, not something a source says in those words.
As in the earlier note, a "término" is rendered as working days and a "plazo" as calendar days.

The facts assumed about the site: the Operator is a legal person in Quito; a Member posts Problems, Solutions and images that anyone can read; each Member has a public page, by Username, of what they posted; anyone, Member or not, can report a post through a form that reaches the Operator by email; a maintainer hides a post or blocks a Login from the command line; images sit in an object store on Sevalla.

## Summary

| Topic | Required | Optional | Unclear |
|---|---|---|---|
| Liability for a Member's post | Nothing specific to hosts: no statute read makes the Operator answer for a post, and none shields it. The general rules apply: damage caused by "malicia o negligencia" is repaired (Código Civil), and crimes need intent or a legal duty to prevent (COIP) | Posting rules that say what may not be posted | Whether a court treats leaving a post up after a report as negligence; no ruling on a host was found |
| Checking posts before they appear | Not required by any text read | | |
| Deadline to act on a report | Only when the report is a person's request about their own personal data: answer and act within 10 working days, and pause the processing within 3 working days when they ask for suspension. Orders from a judge, the SPDP or the intellectual property authority bind on their own terms | Acting on every other report at once | Whether 10 working days or 15 calendar days governs (see the earlier note) |
| Other people's personal data in posts | The LOPDP applies to it; the Operator publishes it without that person's consent, so it must not invite it and must remove it on request unless an exception applies. Sensitive data and identifiable minors are the hard cases | Allowing professional contact data and public servants acting in their role, which the law makes publicly accessible | Whether a community catalogue counts as "contenidos editoriales", which the LOPDP excludes |
| Images | A photograph of a recognisable person is personal data. A minor's image needs the authorisation of the adolescent (15 or older) or of the legal representative | Stripping metadata from uploads | |
| A reporter who is not a Member | The art. 12 notice at the form, a lawful basis, only the data needed, a stated retention period | Letting people report without giving an email address | Whether sending the form is valid consent without a tick box |
| Privacy notice and consent | New purposes (public page by Username, reports, hiding, blocking), their bases, retention periods and any new recipient; a new consent version for existing Members | | |
| Blocking a Login | Its own lawful basis and a stated retention period with periodic review; it is not covered by the consent of ADR 0014 once a Member leaves | | Which basis: contract, consent or legitimate interest; the SPDP's legitimate-interest list does not name it |

## 1. The texts read for this note

- **Constitution of 2008**: arts. 18, 66 (numerals 6, 7, 18, 19 and 20), 88 and 92 ([Constitution][const]).
- **LOC**: read in a consolidated copy whose last reform is the Suplemento of Registro Oficial 432, 20 February 2019 ([LOC 2019][loc-2019]), together with the bill of the 2022 reform as the Asamblea passed it on 21 July 2022 ([LOC 2022 bill][loc-2022-bill]) and the 2023 Reglamento General ([LOC regulation][loc-reg]).
- **COIP**: read in a consolidated copy last modified on 17 February 2021 ([COIP][coip]).
- **Código Civil**: arts. 2214 to 2236 ([Código Civil][cc]).
- **CONA**: arts. 51 to 54, in a 2013 copy ([CONA][cona]).
- **COESCCI**: arts. 212 and 559 to 565, in a copy last modified on 16 May 2023 ([COESCCI][coescci]).
- **Ley de Comercio Electrónico, Firmas Electrónicas y Mensajes de Datos**: consolidated to 7 February 2023 ([Ley de Comercio Electrónico][lce]).
- **Ley Orgánica para el Fortalecimiento de la Ciberseguridad**: Quinto Suplemento of Registro Oficial 290, 22 May 2026 ([RO 290][ro290]).
- **LOPDP and RGLOPDP**: the same copies as the earlier note ([LOPDP][lopdp-text], [RGLOPDP][rglopdp-text]).
- **SPDP norms not read before**: pseudonymisation, anonymisation, blocking, suspension and elimination ([Res. 0030][res-0030], 7 August 2025, in force from signature) and biometric data ([Res. 2026-0039][res-2026-0039], 9 September 2026).
  Family or domestic activities ([Res. 2026-0003][res-2026-0003]) and legitimate interest ([Res. 0041][ro177]) were read again for this question.
- **Corte Constitucional**: [Sentencia 2064-14-EP/21][s2064], 27 January 2021, on photographs as personal data.

Caveats on the texts:

- **Unverified**: the LOC as amended by the Ley Orgánica Reformatoria published in the Segundo Suplemento of Registro Oficial 188, 14 November 2022.
  No consolidated copy later than 2019 and no facsimile of that Registro Oficial was found.
  The bill the Asamblea passed did not touch arts. 4 or 5 and reworded art. 20; the President vetoed part of it and the Corte Constitucional ruled on the veto, so the published text may differ from the bill.
- **Unverified**: the COIP after 17 February 2021.
  It has been reformed several times since, including by a 2021 law on digital sexual violence (Cuarto Suplemento of Registro Oficial 526, 30 August 2021) whose text could not be read, and a comprehensive reform was before the Asamblea in 2026.
  The offences cited in section 2 should be checked against the current text.
- **Unverified**: the CONA and the Código Civil after the dates of the copies read (2013 and 2015), and the COESCCI after May 2023.
  A reform of the CONA's rules on dignity and image in digital settings was being discussed in the Asamblea in 2026.
- [Res. 0030][res-0030] was read in a copy of the signed PDF hosted by a legal publisher; the SPDP's own link still returned "not found" on 2026-12-11.
- **Unverified**: the Registro Oficial publication date of Res. 2026-0039, which enters into force on publication.
- The SPDP's absolved consultations are listed by number only; none was read for this note.
- No judgment of an Ecuadorian court on the liability of a site for what its Members post was found; the search was not exhaustive.

## 2. Liability for what a Member posts

### What the law does not contain

- **No rule on hosts was found.**
  None of the texts read exempts a site from liability for what others post on it, sets a notice-and-takedown procedure, or imposes a duty to review posts before or after they appear.
  The Ley de Comercio Electrónico regulates data messages, electronic signatures and certification bodies; its only liability rules concern certification bodies (arts. 30 and 31, [Ley de Comercio Electrónico][lce]).
- **The communications law does not reach the site.**
  "Esta Ley no regula la información u opinión que de modo personal se emita a través de internet. Esta disposición no excluye las acciones penales o civiles a las que haya lugar por las infracciones a otras leyes que se cometan a través del internet" (art. 4 LOC, [LOC 2019][loc-2019]).
  Its "medios de comunicación social" are organisations that provide mass communication through print, radio, television or subscription audio and video, whose content may also go out over the internet (art. 5 LOC).
  **Reading**: a catalogue that exists only on the web is not such a medium, so the LOC's rules on "responsabilidad ulterior" of media for content not attributed to a person (art. 20 LOC) and the constitutional right of rectification and reply, which runs against "medios de comunicación social" (art. 66 numeral 7 of the [Constitution][const]), do not bind the Operator.
  The Member who posts stays answerable under "otras leyes", as art. 4 says.
- **The 2026 cybersecurity law names platforms but regulates their security, not their content.**
  It defines a "Prestador de servicios digitales" as whoever provides "servicios de procesamiento, almacenamiento, transmisión, intermediación o seguridad de datos y sistemas", "incluyendo servicios en la nube, centros de datos, pasarelas de pago y plataformas de intermediación" ([RO 290][ro290], p. 33).
  Its duties for those providers are security measures and incident cooperation owed to the "entidades contratantes" (art. 20-I), and the title is not enforceable against "personas jurídicas cuya actividad no haya sido previamente clasificada como crítica o esencial por el ente rector" (art. 20-A).
  A "Reglamento de Responsabilidades y Obligaciones de Prestadores de Servicios Digitales y del sector privado" is due within twelve months of the law (its transitional provisions, [RO 290][ro290], p. 61).
  **Unverified**: whether that regulation has been issued and what it says; it is the place where duties for platforms could appear.
- **No law on social networks is in force.**
  News reports say the Asamblea archived a bill to regulate social networks in June 2026 and was debating another on minors' access to them; neither was read, and neither is law.

### What does apply: the general rules

Civil liability:

- "Por regla general todo daño que pueda imputarse a malicia o negligencia de otra persona debe ser reparado por ésta" (art. 2229 of the [Código Civil][cc]); whoever commits a "delito o cuasidelito" that harms another owes compensation (art. 2214).
- "Las imputaciones injuriosas contra la honra o el crédito de una persona dan derecho para demandar indemnización pecuniaria", including moral damage (art. 2231).
  Moral damages are owed by those who "manchen la reputación ajena, mediante cualquier forma de difamación", when the damage is "el resultado próximo de la acción u omisión ilícita del demandado" (art. 2232).
- The action prescribes in four years from the act (art. 2235).
- **Reading**: the standard is fault, not strict liability.
  The Operator does not write the post, so its exposure is for its own negligence, and the clearest case of negligence is knowing that a post harms someone and leaving it up.
  A report is what gives the Operator that knowledge, which is why reports must reach someone who can hide a post.

Criminal liability:

- The offences a post can commit are the poster's: calumny, a false imputation of a crime "por cualquier medio" (art. 182 of the [COIP][coip]); expressions "en descrédito o deshonra" of another, a contravention (art. 396 numeral 1); publishing another person's personal data, messages or images without consent or legal authorisation (art. 178); and revealing data held in files or databases (art. 229).
- A person answers as author when they commit the offence or "no impidan o procuren impedir que se evite su ejecución teniendo el deber jurídico de hacerlo" (art. 42), and as accomplice only when they cooperate "en forma dolosa" (art. 43).
  Intentional omission requires a "posición de garante", which the code ties to a legal or contractual duty of care over a person's life, health, liberty or integrity (art. 28).
- A legal person is criminally liable only "en los supuestos previstos en este Código" and for offences committed for its own or its associates' benefit (art. 49).
- **Reading**: hosting a post without knowing its content fits none of these.
  No text read gives a site a legal duty to prevent its Members' offences.
- Sexual images of minors are different in kind: the code punishes whoever "posea", "almacene" or "transmita" them "por cualquier medio" (art. 104), so the files themselves are the offence.
  **Reading**: such an image must come down the moment it is known.
  Whether the Operator may delete it at once or must keep it for the prosecutor is a question for a lawyer; anyone "podrá" report a crime to the Fiscalía (art. 421), and the duty to report binds only the people art. 422 lists, which do not include a website.

Orders that bind the Operator directly:

- **A judge**, through the constitutional actions: hábeas data lets a person demand access to, and the "rectificación, eliminación o anulación" of, their data held by private entities, and go to a judge "si no se atendiera su solicitud", with damages (art. 92 of the [Constitution][const]).
  The acción de protección lies against a private person when the violation "provoca daño grave" or the affected person is in a state of "subordinación, indefensión o discriminación" (art. 88).
- **The SPDP**, which can order "el cese del tratamiento" and "la eliminación de los datos" as corrective measures (art. 65 LOPDP; art. 25 of [Res. 0030][res-0030]).
- **The intellectual property authority**, which acts "de oficio o a petición de parte" (art. 559 of the [COESCCI][coescci]) and can order, as precautionary measures, "la suspensión de la comunicación pública del contenido protegido en medios digitales, ordenada al infractor o intermediario" and "la suspensión de los servicios del portal web" (art. 565 numerals 3 and 4).
  The code has no procedure by which a rights holder's own notice obliges a site to remove a work; linking to a site is among the acts that need no authorisation (art. 212 numeral 24).

## 3. What a report obliges the Operator to do, and by when

No text read sets a deadline for acting on a report as such.
What a report triggers depends on what it is.

| The report is | Duty | Deadline | Source |
|---|---|---|---|
| A person asking that their own personal data in a post or image be removed, corrected or no longer shown | Answer yes or no, notify and execute; record the request | 10 working days (art. 62 LOPDP), against 15 calendar days in the article on each right | arts. 14, 15, 16 and 62 LOPDP; art. 15 RGLOPDP |
| The same person asking that the processing be paused while the request is examined (suspension) | Stop the processing; hiding the post does this | 3 working days | art. 19 LOPDP; art. 16 of [Res. 0030][res-0030] |
| A Member withdrawing consent | Stop processing that Member's data | 3 working days | art. 18 of [Res. 0030][res-0030] |
| An order of a judge, the SPDP or the intellectual property authority | Comply | As the order says | section 2 |
| Anything else: insults, falsehoods, spam, a copied image, a post in the wrong place | None stated | None stated; the fault standard of section 2 applies | art. 2229 Código Civil |

Notes on the first row:

- The person does not need to be a Member: the rights belong to the "titular", whoever they are (arts. 13 to 16 LOPDP).
- A deletion request succeeds when, among other grounds, the processing does not comply with the law's principles or "afecte derechos fundamentales o libertades individuales" (art. 15 numerals 1 and 5 LOPDP).
- It may be refused when the requester is not the titular, when the data is needed "para ejercer el derecho a la libertad de expresión y opinión", or when granting it would harm third parties' rights and the Operator shows that in its reply (art. 18 numerals 1, 5 and 7 LOPDP).
  A refusal must be justified; refusing without justification or answering late is a minor infraction (art. 67 numeral 1 LOPDP).
- On paper a request states the titular's full name and identity-card or passport number and attaches proof of identity (art. 13 RGLOPDP).
  **Reading**: a report form cannot collect that, and should not; when a report turns out to be a rights request, the Operator can ask for clarification once, within 5 working days (art. 14 RGLOPDP, in the earlier note), or simply hide the post, which needs no proof of identity because it harms nobody's data.
- When deletion is granted, the Operator gives the titular "un documento que acredite la eliminación" and tells every processor to delete within 3 working days (arts. 20 and 23 of [Res. 0030][res-0030]).
  Elimination means "supresión definitiva", so that the data is no longer "accesibles ni recuperables" (art. 3.3).
  **Reading**: a post or image removed for this reason must leave the object store and, in time, the backups; a hidden row is suspension, not elimination.

**Reading** for the report flow:

- Hiding first and deciding afterwards satisfies every row of the table: it is the suspension of art. 19 LOPDP, it ends the knowledge-plus-inaction that section 2 identifies as the risk, and it is reversible.
- The emailed report must reach a mailbox that is read at least every working day, or the 3 working days cannot be met.
- A log of reports that concern personal data (date received, what was asked, date answered, outcome) is the record art. 15 RGLOPDP requires; ADR 0017 already keeps such a log for emailed requests.

## 4. Personal data of other people inside posts and images

### Required

- **The LOPDP covers it.**
  A name, an address, a telephone number or a face in a post identifies a person "directa o indirectamente" (art. 4 LOPDP).
  "La fotografía de una persona constituye efectivamente un dato personal, ya sea porque identifica al individuo o porque lo hace identificable", including when the face is not shown but other elements allow recognition ([Sentencia 2064-14-EP/21][s2064], para. 78).
- **The Member who posts it cannot rely on the domestic exclusion.**
  "La difusión de datos personales a un número indeterminado de personas constituirá un tratamiento sujeto a la LOPDP y al RGLOPDP, sin perjuicio de que la actividad se hubiere iniciado en un ámbito familiar o doméstico" (art. 4.2 of [Res. 2026-0003][res-2026-0003]); data reachable through "redes sociales y plataformas digitales" is "difusión pública" (art. 3.1).
- **The Operator is a responsable for it too.**
  A responsable is whoever "solo o conjuntamente con otros decide sobre la finalidad y el tratamiento" (art. 4 LOPDP), and the Operator stores and publishes the post.
  The LOPDP has no rule for hosts or intermediaries that would say otherwise.
- **Publication needs a basis the Operator usually lacks.**
  The Constitution requires "la autorización del titular o el mandato de la ley" to collect or disseminate personal data (art. 66 numeral 19, [Constitution][const]), and the LOPDP requires the titular's consent to communicate data to third parties unless an exception applies (arts. 33 and 36 LOPDP).
  The third person never consented.
- **Sensitive data is prohibited** unless the titular gave explicit consent or "ha hecho manifiestamente públicos" the data (art. 26 LOPDP).
  Sensitive data covers ethnicity, gender identity, religion, ideology, political affiliation, judicial past, migratory status, sexual orientation, health, and biometric and genetic data (art. 4 LOPDP).
  **Reading**: a Problem that says a named neighbour is ill, undocumented or has a criminal record is the worst case.
- **Minors' data is a special category** (art. 25 LOPDP), and the CONA adds its own bans: no publication of images or written references that identify a child or adolescent who was a victim of mistreatment, abuse or a crime, or who is accused of an offence, and "no se podrá utilizar públicamente la imagen de un adolescente mayor de quince años, sin su autorización expresa; ni la de un niño, niña o adolescente menor de dicha edad, sin la autorización de su representante legal" (art. 52 of the [CONA][cona]).
- **A face in a photograph is not sensitive biometric data by itself.**
  Biometric data is sensitive "cuando su tratamiento se realiza a través de medios que permitieren o tuvieren por finalidad identificar de manera unívoca a una persona natural"; otherwise the general rules apply (art. 3 of [Res. 2026-0039][res-2026-0039]).
  **Reading**: storing and showing photographs is outside that norm as long as the site runs no face recognition on them.

### What may be posted about other people

- Some data is open by law: "Son accesibles al público y susceptibles de tratamiento" the contact data of professionals and the data of traders, of representatives and partners of legal persons, and of public servants, when it concerns their profession, business or office and is limited to names, functions, postal or electronic address and professional telephone (art. 2 LOPDP, last paragraph).
  **Reading**: a Solution that names its maintainers with their public contact, and a Problem that names a public office or a business, fit this.
- Data about legal persons is outside the law (art. 2 letter g LOPDP).

### Reading: what follows for posting rules

- The rules a Member accepts should say: do not post other private people's names, addresses, telephone numbers, identity numbers or photographs, and never anything that identifies a minor.
- The form that takes an image should say the same next to the file field.
- Neither the LOPDP nor any other text read requires the Operator to screen posts for this; the duties begin when someone objects (section 3).
- The law tells a responsable that did not obtain data from the titular to inform that person within 30 days or at the first communication (art. 12 LOPDP).
  The Operator cannot know who is mentioned in a free-text post, so it cannot do this; discouraging such data and removing it on request is what remains.

### Optional

- Removing metadata (location, device) from uploaded images, as data minimisation (art. 10 letter e and art. 39 LOPDP, in the earlier note).

### Unclear

- **"Otros contenidos editoriales".**
  The LOPDP does not apply to "actividades periodísticas y otros contenidos editoriales" (art. 2 letter d), and data whose processing is regulated by specialised rules on freedom of expression follows those rules and the law's principles (art. 11 LOPDP).
  Neither the RGLOPDP nor any SPDP norm read defines editorial content.
  **Reading**: a catalogue of needs written by its Members is not journalism, and relying on this exclusion would be unsafe.
- Whether the Member who posts another person's data, the Operator, or both answer before the SPDP.
  The definition of responsable allows both; no SPDP decision on it was found.

## 5. A person who reports without being a Member

### Required

- Whatever the form collects about the reporter (an email address, a name, the text they write) is personal data obtained directly from them, so the art. 12 information is due "en el momento mismo de la recogida" (art. 12 LOPDP).
  **Reading**: a short notice on the form with a link to the Privacy notice, as the login screen does under ADR 0014.
- A lawful basis (art. 7 LOPDP).
  When the report is a rights request, the Operator must receive, answer and record it, which is processing "en cumplimiento de una obligación legal" (art. 7 numeral 2; art. 62 LOPDP; art. 15 RGLOPDP).
  For any other report the basis that fits is the reporter's consent, shown by "clara acción afirmativa" (art. 5 RGLOPDP).
- Only the data needed (art. 10 letter e LOPDP).
  **Reading**: nothing in the law requires a reporter to identify themselves, so the email address can be optional and asked for only "if you want an answer".
- A retention period for reports, stated in the Privacy notice (art. 12 numeral 4 and art. 10 letter i LOPDP).
- The reporter's identity is not passed to the Member whose post was reported: that would be a communication to a third party, which needs the reporter's consent (art. 33 LOPDP).
- **The mailbox is a processor.**
  A report "reaches the Operator by email", so the reporter's data passes through whoever sends the message and whoever hosts the Operator's mailbox.
  Each is an encargado that needs a written contract (art. 34 LOPDP) and a line in the Privacy notice (art. 12 numeral 10), as ADR 0014 already requires for Sevalla and the email sender.

### Unclear

- Whether pressing "send" on a form that shows the notice is a valid "acción afirmativa", or an unticked box is needed as on the first-login screen.
  The regulation says silence or inaction is not consent (art. 5 RGLOPDP); it does not describe forms.
  An unticked box is the safe course when an email address is given.
- A report about a post is also data about the Member who posted it.
  The Member's right of access covers "all their data" (art. 13 LOPDP), and the exceptions of art. 18 LOPDP do not list access.
  **Reading**: a Member could ask what reports exist about their posts; the answer can describe them without revealing who reported.

## 6. What the Privacy notice and the consent must add

The earlier note lists the 17 items of art. 12 LOPDP.
Opening the site for posting changes these:

- **Purposes and types of processing** (items 1, 3 and 7): publishing what a Member posts, including images; a public page that gathers everything posted under one Username; receiving and handling reports; hiding posts; blocking a Login.
- **Legal basis** (item 2) for each of them; section 7 covers the block.
- **Retention** (item 4): how long posts, images, hidden posts, reports and blocks are kept, and that posts stay without the Member's name after leaving the site (ADR 0017).
- **Recipients** (item 10): the object store if it is a different provider or country from the one already named, and the mailbox provider that receives reports.
- **Consequences** (item 11): that a post that breaks the rules may be hidden and a Login blocked.
- **Rights** (items 14 and 16): that a person who is not a Member can ask for their data in a post or image to be removed, and where.
- **Automated decisions** (item 17): none, as long as a maintainer decides each hide and each block by hand; the right not to be subject to automated decisions concerns decisions "producto de procesos automatizados" (art. 20 LOPDP).

On consent:

- Consent must be "específica" and "informada", and recorded for each purpose when there are several (art. 8 LOPDP, in the earlier note).
  ADR 0014's consent covers showing the Username "next to what they post".
  **Reading**: a page that lists everything a Username has posted is a new way of disseminating the same data, closer to a profile, and should be named in the consent text.
- ADR 0014 already says that a material change to the Privacy notice bumps the consent version and shows the consent screen again to Members on an older one.
  **Reading**: the changes above are material (new purposes, new kinds of data, possibly a new recipient), so the pull request that ships posting bumps the version.
- An image a Member uploads of themselves is their own personal data, published with their consent; the consent text should say images are public.
- A Member aged 15 to 17 consents alone to their own data (art. 21 LOPDP) and authorises the public use of their own image (art. 52 of the [CONA][cona]); the age rule of ADR 0014 therefore also covers a Member's own photograph.
- Portability covers what a Member provided (the earlier note, section 5), which from now on includes their posts and images.

## 7. Blocking a Login

### Does a block need its own legal basis?

- **Yes.**
  A block is a stored fact about an identifiable person: that the holder of this email address or Google Account may not use the site.
  Keeping it in a keyed or hashed form does not change that: pseudonymised data "mantendrán el estatus de datos personales" (art. 5 of [Res. 0030][res-0030]).
  Every processing needs one of the bases of art. 7 LOPDP.
- **The consent of ADR 0014 does not carry it far.**
  Consent can be withdrawn at any time, and on withdrawal the Operator must stop processing within 3 working days and delete (art. 8 and art. 15 numeral 6 LOPDP; art. 18 of [Res. 0030][res-0030]).
  Under ADR 0017 leaving the site erases the Member's Logins at once.
  A block that rests on consent, or that lives on the Login row, ends the moment the blocked Member leaves, and they can return as a new Member.
- **Deletion has exceptions that can hold a block in place.**
  The rights of deletion and opposition do not proceed when the data is needed "para el cumplimiento de una obligación legal o contractual", "para la formulación, ejercicio o defensa de reclamos", or when third parties' rights would be harmed and the responsable shows it in its reply (art. 18 numerals 2, 4 and 5 LOPDP).
  After the purpose is fulfilled, data may be kept in "bloqueo", with restricted access, "únicamente si existiere una base de legitimación que lo habilite" (arts. 12 to 14 of [Res. 0030][res-0030]).
  Note that "bloqueo" in the SPDP's vocabulary means restricting access to data, not blocking a Login.

### Which basis: unclear

| Basis | For | Against |
|---|---|---|
| Contract (art. 7 numeral 5 LOPDP) | Rules for posting that a Member accepts are obligations; enforcing them, including after the Member leaves, is "cumplimiento de obligaciones contractuales", and it engages the art. 18 numeral 2 exception | The earlier note found it unsettled whether accepting a free site's terms is a contract, and ADR 0014 chose consent for that reason |
| Consent (art. 7 numeral 1) | Certain to be valid while it lasts | Revocable; does not survive leaving |
| Legitimate interest (art. 7 numeral 8) | Protecting the site and its Members from abuse is the natural description | The SPDP admits it "exclusivamente en los casos previstos en este título" (art. 10 of [Res. 0041][ro177]); the cases are direct marketing, fraud prevention, corporate groups, security of networks and systems, and video surveillance. Fraud prevention allows keeping "listas de bloqueo y evidencias por el tiempo estrictamente necesario para prevenir reincidencias" (art. 12), but it is written for fraud and money laundering; network security (art. 14) is written for attacks on confidentiality, integrity or availability. A prior written balancing test is mandatory (arts. 5 and 6) |

**Reading**:

- The most defensible design states the block in the rules a Member accepts and in the Privacy notice, keeps only what is needed to recognise the Login again (a keyed hash of the identifier, not the address), and relies on contract while the person is a Member and on the art. 18 exceptions after they leave.
- That contradicts ADR 0017 as written, which deletes every trace of a Login when a Member leaves; the ticket that decides the block must either accept that a blocked Member can come back or amend that ADR, and say so.
- The question can be put to the SPDP in a consultation, as the earlier note recommends for the "gran escala" score.

### How long may a block be kept?

- No text read sets a maximum.
- Data is kept no longer than its purpose needs, and the responsable "establecerá plazos para su supresión o revisión periódica" (art. 10 letter i LOPDP; art. 8 RGLOPDP, in the earlier note).
  How long blocked data is kept "dependerá de la evaluación del riesgo y la necesidad" (art. 14 of [Res. 0030][res-0030]).
- **Reading**: a block with no end date and no review is the one thing the text rules out.
  A fixed period, or an indefinite block reviewed on a schedule and lifted on request, both fit; the period goes in the Privacy notice (art. 12 numeral 4 LOPDP).
- Nothing read requires a hearing or a warning before blocking.
  The blocked person keeps their data rights: they can ask what is held about them and contest it with the Operator and then the SPDP (arts. 13, 62 and 64 LOPDP).

## 8. What this adds to the opening checklist

All of it is **Reading**: steps that follow from the sections above, for the specs to place.

- Posting rules in Spanish, accepted with the consent, that forbid other people's personal data, anything identifying a minor, and content that is not the Member's to post.
- The Privacy notice and consent text updated as in section 6, with a new consent version.
- A report form that works without logging in, shows a short notice, and does not require an email address.
- A mailbox for reports read every working day, with its provider named in the Privacy notice and its processing terms checked.
- A way to hide a post within 3 working days of a request, and a way to delete a post and its images for good.
- A log of reports that concern personal data.
- A decision on the basis and retention of a block, written into the Privacy notice, and a balancing test on file if legitimate interest is chosen.
- The record of processing activities and the risk analysis that ADR 0014 lists, extended to posts, images, reports and blocks.

## 9. What could not be verified, in one place

- The LOC as amended in November 2022, and so whether arts. 4, 5 and 20 still read as quoted (section 1).
- The COIP after February 2021, the CONA after 2013, the Código Civil after 2015 and the COESCCI after May 2023 (section 1).
- Whether the regulation on digital service providers ordered by the 2026 cybersecurity law exists and whether it puts duties on a site like this one (section 2).
- Whether an Ecuadorian court has held a site liable for a Member's post, and what counts as acting in time after a report (sections 2 and 3).
- Whether the Operator may delete illegal images of minors at once or must preserve them for the prosecutor (section 2).
- Whether a community catalogue is "contenido editorial" outside the LOPDP (section 4).
- Whether sending a report form is valid consent without a tick box (section 5).
- Which lawful basis supports blocking a Login and keeping the block after the Member leaves (section 7).
- The Registro Oficial publication date of Res. 2026-0039 (section 1).
- The SPDP's absolved consultations were not read.

The fourth, sixth and eighth items are the ones a lawyer or an SPDP consultation should settle before the announcement.

## Sources

Primary legal texts:

- [Constitución de la República del Ecuador (Asamblea Nacional)][const].
- [Ley Orgánica de Comunicación, consolidated to Registro Oficial Suplemento 432, 20 February 2019 (Casa de la Cultura Ecuatoriana)][loc-2019].
- [Proyecto de Ley Orgánica Reformatoria de la Ley Orgánica de Comunicación, as passed on 21 July 2022 (Corte Constitucional archive)][loc-2022-bill].
- [Reglamento General a la Ley Orgánica de Comunicación, Decreto 850, consolidated to 25 November 2024 (Consejo de Comunicación)][loc-reg].
- [Código Orgánico Integral Penal, consolidated to 17 February 2021 (Ministerio de Defensa)][coip].
- [Código Civil (ETAPA)][cc].
- [Código de la Niñez y Adolescencia (Registro Civil)][cona].
- [Código Orgánico de la Economía Social de los Conocimientos, Creatividad e Innovación, modified to 16 May 2023 (UNEMI)][coescci].
- [Ley de Comercio Electrónico, Firmas Electrónicas y Mensajes de Datos, consolidated to 7 February 2023 (Consejo de Comunicación)][lce].
- [Ley Orgánica para el Fortalecimiento de la Ciberseguridad, Registro Oficial, Quinto Suplemento No. 290, 22 May 2026 (Corte Constitucional archive)][ro290].
- [Transcription of the LOPDP (Universidad de las Fuerzas Armadas ESPE)][lopdp-text].
- [Transcription of the RGLOPDP (ESPOL repository)][rglopdp-text].

Superintendencia de Protección de Datos Personales:

- [Res. SPDP-SPD-2025-0030-R, pseudonymisation, anonymisation, blocking, suspension and elimination (copy of the signed PDF hosted by Fiel Web)][res-0030].
- [Res. SPDP-SPD-2025-0041-R, legitimate interest, in Registro Oficial Suplemento No. 177, 3 December 2025][ro177].
- [Res. SPDP-SPD-2026-0003-R, family or domestic activities][res-2026-0003].
- [Res. SPDP-SPD-2026-0039-R, biometric data][res-2026-0039].
- [Resolutions index][spdp-res].

Corte Constitucional:

- [Sentencia No. 2064-14-EP/21, 27 January 2021][s2064].

Earlier research:

- [`ecuador-data-protection.md` on the branch `research/ecuador-data-protection`][prior].

[prior]: https://github.com/redplanettribe/problem_repo/blob/research/ecuador-data-protection/docs/research/ecuador-data-protection.md
[const]: https://www.asambleanacional.gob.ec/sites/default/files/documents/old/constitucion_de_bolsillo.pdf
[loc-2019]: https://www.casadelacultura.gob.ec/lotaip/19/2019/Julio/ley_organica_comunicacion.pdf
[loc-2022-bill]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/e2NhcnBldGE6J3NvcnRlbycsIHV1aWQ6JzhhNGE2M2RjLTUxNDAtNDAzYy1hZjRhLWMwZWQ2ODhlOTc2NS5wZGYnfQ==
[loc-reg]: https://www.consejodecomunicacion.gob.ec/wp-content/uploads/2026/05/REGLAMENTO-GENERAL-A-LA-LEY-ORGANICA-DE-COMUNICACION.pdf
[coip]: https://www.defensa.gob.ec/wp-content/uploads/downloads/2021/03/COIP_act_feb-2021.pdf
[cc]: https://www.etapa.net.ec/Portals/0/TRANSPARENCIA/Literal-a2/CODIGO-CIVIL.pdf
[cona]: https://www.registrocivil.gob.ec/wp-content/uploads/downloads/2014/01/este-es-06-C%C3%93DIGO-DE-LA-NI%C3%91EZ-Y-ADOLESCENCIA-Leyes-conexas.pdf
[coescci]: https://www.unemi.edu.ec/wp-content/uploads/2023/07/CODIGO-ORGANICO-DE-LA-ECONOMIA-SOCIAL-DE-LOS-CONOCIMIENTOS-COESCCI.pdf
[lce]: https://www.consejodecomunicacion.gob.ec/wp-content/uploads/downloads/2023/10/lotaip/LEY%20DE%20COMERCIO%20ELECTR%c3%93NICO,%20FIRMAS%20ELECTR%c3%93NICAS%20Y%20MENSAJES%20DE%20DATOS.pdf
[ro290]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/eyJjYXJwZXRhIjoicm8iLCJ1dWlkIjoiYTU2YzBiOTQtNzU3ZC00YzQ3LTk2NTItMTJiNjFkZGZiMDQzLnBkZiJ9
[lopdp-text]: https://usgn.espe.edu.ec/wp-content/uploads/2025/06/LEY-ORGANICA-DE-PROTECCION-DE-DATOS-PERSONALES.pdf
[rglopdp-text]: https://www.dspace.espol.edu.ec/bitstream/123456789/58917/3/REGLAMENTO%20DE%20LA%20LEY%20ORG%C3%81NICA%20DE%20PROTECCI%C3%93N%20DE%20DATOS%20PERSONALES.pdf
[res-0030]: https://www.fielweb.com/App_Themes/InformacionInteres/RESOLUCI_N_N_SPDP_SPD_2025_0030_R_1754663847.pdf
[ro177]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/eyJjYXJwZXRhIjoicm8iLCJ1dWlkIjoiMjdjZjI1NGYtMjZiZS00ZDYzLWIxMjEtOTJlMTE4NGU1ZmM3LnBkZiJ9
[res-2026-0003]: https://www.spdp.gob.ec/wp-content/uploads/2026/08/03.01.01-SPSP-SPD-2026-0003-R-Norma-general-para-el-tratamiento-en-actividades-familiares-o-domesticas-signed.pdf
[res-2026-0039]: https://www.spdp.gob.ec/wp-content/uploads/2026/10/SPDP-SPD-2026-0039-R-Norma-General-para-el-Tratamiento-de-Datos-Biometricos-signed.pdf
[spdp-res]: https://www.spdp.gob.ec/resoluciones/
[s2064]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/e2NhcnBldGE6J3RyYW1pdGUnLCB1dWlkOic1MDM5NmI5Ny1hZmFiLTQ1OWEtYWRlMC1jNjdmNzM1NTMzYjAucGRmJ30=
