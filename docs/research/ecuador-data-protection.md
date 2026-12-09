# Research: what Ecuador's data protection law requires of a site that stores Members

This is research, not legal advice: it reports what the legal texts say and where they are unclear, and a lawyer admitted in Ecuador should confirm anything the project relies on.

Question: [#105](https://github.com/redplanettribe/problem_repo/issues/105), part of the map [#102](https://github.com/redplanettribe/problem_repo/issues/102).
Researched on 2026-12-09 against primary sources: the Ley Orgánica de Protección de Datos Personales (LOPDP) as published in the Registro Oficial, its Reglamento General (RGLOPDP), the law that amended the LOPDP in 2026, and the resolutions and absolved consultations published by the Superintendencia de Protección de Datos Personales (SPDP) on `spdp.gob.ec`.
Law-firm summaries were used only to locate documents and are not cited as authority.

Each claim cites an article and a source.
"Art. 12 LOPDP" means article 12 of the law, "art. 19 RGLOPDP" means article 19 of the regulation, and "Res. 0041" means SPDP resolution `SPDP-SPD-2025-0041-R`; the sources are listed [at the end](#sources).
Items marked **Unverified** could not be confirmed from a primary source.
Items marked **Reading** are this note's own application of the text to the site, not something a source says in those words.
The texts set some deadlines as a "plazo" and others as a "término"; this note renders a "término" as working days and a "plazo" as calendar days, which is the usual meaning in Ecuadorian administrative law but was not checked against the Código Orgánico Administrativo.

The facts assumed about the site: it is run from Quito, it stores a login identifier (such as an email address) and a unique username for each Member, it shows that username next to the Problems and Solutions the Member posts, and production runs on Sevalla in the `us-ashburn-1` region in the United States ([`sevalla-domains.md`](sevalla-domains.md)).

## Summary

| Topic | Required | Optional | Unclear |
|---|---|---|---|
| Scope | The LOPDP applies in full; there is no exemption for small or non-profit operators | | How fines are computed for an operator with no turnover |
| Lawful basis | One of the eight bases of art. 7 LOPDP; consent is the one that certainly fits | Relying on "contract" instead of consent | Whether accepting a free site's terms counts as a contract |
| First login | The full art. 12 notice at the moment the data is collected, and a clear affirmative act if consent is the basis | Layered notice | |
| Privacy notice | The 17 items of art. 12 LOPDP, in clear and simple language, permanently available | Kichwa or other languages | Whether "Spanish" is mandated by name outside Res. 0041 |
| Rights | Access, rectification, deletion, opposition, portability, suspension; free; answered in 10 to 15 days | A self-service page in the site | Whether the 10-day or the 15-day limit governs |
| Registration | Report the processing to the Registro Nacional de Protección de Datos Personales | | Whether that registry is operating yet |
| Records and risk | A documented risk analysis; very probably a record of processing activities | | |
| Data protection officer | Only if a trigger applies | Voluntary designation | Whether the SPDP's "gran escala" score reaches 6 for this site, which would force one |
| Breach | Notify the SPDP within 5 working days and Members within 3 | | Which sector regulator and which CSIRT must also be told |
| Hosting abroad | A written processor contract with Sevalla; tell Members where the data is | | Whether any transfer formality applies despite the SPDP saying a processor is not a transfer |
| Minors | Under 15: consent of the legal representative; 15 to 17: the adolescent's own explicit consent | Limiting Members to 15+ or 18+ | How age or parental consent must be verified |

## 1. The texts in force

- **LOPDP**: published in the Quinto Suplemento of Registro Oficial No. 459 on 26 May 2021, in force from that date (Disposición Final LOPDP, [RO 459][lopdp-ro]).
  Its sanctions chapter entered into force two years later, on 26 May 2023 (Disposición Transitoria Primera LOPDP, [RO 459][lopdp-ro]).
- **One amendment was found**: article 14 of the reforming provisions of the Ley Orgánica para el Fortalecimiento de la Ciberseguridad replaced the first paragraph of art. 43 LOPDP, on breach notification ([RO 290, Quinto Suplemento, 22 May 2026, p. 60][ro290]).
  Section 6 quotes the new wording.
- **RGLOPDP**: Decreto Ejecutivo 904, Tercer Suplemento of Registro Oficial No. 435, 13 November 2023, in force from publication (Disposición Final RGLOPDP, [SPDP copy][rglopdp-spdp]).
- **SPDP norms since 2024** that bear on this question, all listed on the authority's [resolutions page][spdp-res]:
  the data protection officer regulation ([Res. 0028][res-0028], 30 July 2025),
  legitimate interest ([Res. 0041][ro177], Registro Oficial Suplemento 177, 3 December 2025),
  national and international transfers ([Res. 0024][res-0024], 25 July 2025, and [Res. 2026-0004][res-2026-0004], 28 January 2026),
  family or domestic activities ([Res. 2026-0003][res-2026-0003], 26 January 2026),
  large-scale processing ([Res. 2026-0005][res-2026-0005], 2 February 2026),
  breach notifications ([Res. 2026-0040][res-2026-0040], 9 September 2026)
  and portability ([Res. 2026-0051][res-2026-0051], 25 November 2026).
- The SPDP's own annual review of the law, approved on 4 December 2026, concludes that "la LOPDP mantiene su vigencia y pertinencia" and leaves any "eventual reforma del marco legal" to later reviews ([Informe de Evaluación 2026, pp. 9 and 33][informe-2026], approved by [Res. 2026-0054][res-2026-0054]).

Caveats on the texts:

- The Registro Oficial facsimiles of the LOPDP and the RGLOPDP are scanned images.
  They were read through text transcriptions published by Ecuadorian universities ([LOPDP][lopdp-text], [RGLOPDP][rglopdp-text]), and the deadlines and ages in arts. 12, 14, 15, 16 and 24 LOPDP were spot-checked against the facsimile; SPDP documents quote arts. 47 to 50 LOPDP and arts. 38, 48 and 52 RGLOPDP in the same words.
- **Unverified**: that art. 43 is the only amendment to the LOPDP.
  No official consolidated text was found; the SPDP's "Marco Normativo" page lists the 2021 law and the 2023 regulation without amendments ([Marco Normativo][spdp-marco]), and the university transcriptions predate the 2026 amendment.
- **Unverified**: the Registro Oficial publication dates of Res. 2026-0004, 2026-0005, 2026-0040 and 2026-0051.
  Each says it enters into force "a partir de su publicación en el Registro Oficial", so the last one, signed on 25 November 2026, may not be in force yet.
- **Unverified**: the text of Res. `SPDP-SPD-2025-0030-R` on pseudonymisation, anonymisation, blocking and elimination, which matters for what happens to a Member's posts when they leave.
  The link on the SPDP's resolutions page returned "not found" on 2026-12-09.

## 2. Does the law apply, and who is who

### Required

- The law applies to any processing of personal data, automated or not (art. 2 LOPDP, [RO 459][lopdp-ro]).
  An email address and a username identify a person "directa o indirectamente", so both are "datos personales" (art. 4 LOPDP).
- It applies because the processing is decided from Ecuador: the law covers a "responsable" domiciled anywhere in the national territory, wherever the servers are (art. 3 numerals 1 and 2 LOPDP; art. 2 RGLOPDP, [RGLOPDP][rglopdp-spdp]).
- Whoever decides why and how Member data is processed is the **responsable del tratamiento**; a natural person can be one (art. 4 LOPDP).
  A provider that processes the data on the responsable's behalf, such as the hosting company, is an **encargado del tratamiento** (art. 4 LOPDP).
  The Member is the **titular**.
- **No exemption for small or non-profit operators was found** in the LOPDP, the RGLOPDP or the SPDP norms read.
  The exclusions of art. 2 LOPDP are: family or domestic activities, deceased persons, anonymised data, journalism and editorial content, disaster risk and state security, criminal investigation by the state, and data about legal persons.
- The family-or-domestic exclusion does not cover a public site.
  It is limited to "un entorno de amistad, parentesco o grupo personal cercano" (art. 4 numeral 1 RGLOPDP), and it is lost when data is disseminated "a un número indeterminado de personas" (art. 4.2 of [Res. 2026-0003][res-2026-0003]).
- Lack of resources is not a defence: "La incapacidad de asumir los costos no es excusa para el incumplimiento", although the SPDP must weigh "el volumen del tratamiento de los datos y la capacidad económica del responsable" (art. 35 RGLOPDP).
- The SPDP's officer regulation applies its mandatory cases "aun cuando no persiguieren fin de lucro" (art. 10 of [Res. 0028][res-0028]).

### What does scale with size

- Security measures take into account "los costos de aplicación" and the volume and category of the data (art. 37 LOPDP).
- The record of processing activities is mandatory by default only from 100 workers, with the exceptions in section 6 (arts. 38 and 39 RGLOPDP).
- The data protection officer and the impact assessment depend on the kind and scale of processing, not on the operator's size (section 6).

### Unclear

- Fines are a percentage of "volumen de negocio": 0.1% to 0.7% for minor infractions and 0.7% to 1% for serious ones (arts. 71 and 72 LOPDP), and turnover means sales of products and services (art. 73 LOPDP).
  **Unverified**: how the SPDP computes a fine for an operator with no sales; the calculation model annexed to `SPDP-SPD-2025-0022-R` was not read.
  Independently of fines, the SPDP can order corrective measures (art. 65 LOPDP).

## 3. Lawful basis, and what must happen at first login

### Required

- Processing is lawful only under one of eight conditions (art. 7 LOPDP): consent, legal obligation, court order, public-interest mission, performance of a contract or pre-contractual steps requested by the titular, vital interests, publicly accessible databases, or legitimate interest.
- **Legitimate interest is not available for running Member login.**
  The SPDP allows it "exclusivamente en los casos previstos en este título": direct marketing, fraud prevention, communication inside a corporate group, security of networks and IT systems, and video surveillance (arts. 10 to 15 of [Res. 0041][ro177]).
  It also demands a prior, written "evaluación de ponderación", and omitting it is a serious infraction (arts. 5 and 6 of [Res. 0041][ro177]).
- **Consent (art. 7 numeral 1) is the basis that certainly fits.**
  To be valid it must be "libre", "específica", "informada" and "inequívoca" (art. 8 LOPDP).
  It must show through "una declaración, pronunciamiento ... o clara acción afirmativa", and "El silencio o la inacción, por sí solos, no presumen el consentimiento" (art. 5 RGLOPDP).
  The responsable must be able to prove it was given (art. 5 RGLOPDP).
  If there are several purposes, consent must be recorded for each (art. 8 LOPDP).
- Consent can be withdrawn at any time, without a reason, through a procedure "sencillo, similar al proceder con el cual recabó el consentimiento" (art. 8 LOPDP).
  On withdrawal the responsable must stop processing that Member's data (art. 6 RGLOPDP), and the Member gains the right to deletion (art. 15 numeral 6 LOPDP).
- **Whatever the basis, the notice comes first.**
  When data is obtained from the titular, the information of art. 12 LOPDP must be given "de forma previa a este, es decir, en el momento mismo de la recogida del dato personal" (art. 12 LOPDP).
  Section 4 lists that information.
- Only the data needed for the purpose may be collected (art. 10 letter e LOPDP), and by default only what each purpose needs may be processed (art. 39 LOPDP).
  A profile that is only a username is consistent with this.
- Showing the username in public is a "comunicación": the definition includes "difusión" and "divulgación" to anyone other than the titular, the responsable or the encargado (art. 4 LOPDP).
  Communication to third parties needs the titular's informed consent unless an exception of art. 36 LOPDP applies (art. 33 LOPDP).
  **Reading**: the notice and the consent at first login should say plainly that the username is published next to what the Member posts.

### Reading: what this means on the first-login screen

- Before or on the screen where the person types their email address, show who runs the site, what is collected, why, and a link to the full privacy notice.
- Ask for an explicit act that is not bundled with anything else, such as an unticked box or a button whose label states the acceptance; a pre-ticked box or "by continuing you accept" is silence or inaction under art. 5 RGLOPDP.
- Store when and to which version of the notice each Member consented, because the responsable carries the proof (art. 5 RGLOPDP).
- Do not reuse the email address for anything not listed, such as a newsletter, without separate consent (art. 8 and art. 10 letter d LOPDP).
- Offer a way to withdraw that is as easy as joining, which in practice is a "delete me" control (art. 8 LOPDP).

### Optional

- Relying on the contract basis (art. 7 numeral 5 LOPDP) for the data strictly needed to provide the login.
  Even then the art. 12 notice at collection is mandatory, and consent is still needed if minors may become Members (section 8).
- Presenting the notice in layers.
  The SPDP expressly accepts information "por capas" for legitimate-interest processing (art. 4.4 of [Res. 0041][ro177]); no rule on layering was found for other bases.
- Using legitimate interest for security logs of the login system, under art. 14 of [Res. 0041][ro177], with the written evaluation that resolution requires.

### Unclear

- Whether accepting the terms of a free community site is a "contrato" for art. 7 numeral 5 LOPDP.
  No SPDP resolution or consultation read addresses it.
  Consent avoids the question.

## 4. The privacy notice: contents and language

### Required contents

Art. 12 LOPDP gives the titular the right to be informed of the following, and a site that collects data directly must do so at collection ([RO 459][lopdp-ro]):

1. The purposes of the processing.
2. The legal basis.
3. The types of processing.
4. The retention period.
5. The existence of a database holding their data.
6. The origin of the data, when not obtained from the titular.
7. Other purposes and later processing.
8. The identity and contact details of the responsable, "que incluirá: dirección del domicilio legal, número de teléfono y correo electrónico".
9. The identity and contact details of the data protection officer, when there is one.
10. National or international transfers or communications, with the recipients or classes of recipient, the purposes and the safeguards.
11. The consequences of providing or refusing the data.
12. The effect of providing wrong or inaccurate data.
13. The possibility of withdrawing consent.
14. The existence of the rights of access, deletion, rectification and updating, opposition, annulment, limitation of processing and not being subject to solely automated decisions, and how to exercise them.
15. How to exercise portability.
16. Where and how to complain to the responsable and to the SPDP.
17. The existence of automated evaluations and decisions, including profiling.

Other required properties:

- The notice must be permanently available: "No mantener disponibles políticas de protección de datos personales" is a minor infraction (art. 67 numeral 3 LOPDP), and having such policies is an obligation (art. 47 numeral 4 LOPDP).
- Retention must be stated and bounded: data is kept no longer than the purpose needs, and the responsable "establecerá plazos para su supresión o revisión periódica" (art. 10 letter i LOPDP; art. 8 RGLOPDP).
- Item 8 means a legal address and a telephone number of the responsable are published, which is a real cost for a project run by an individual.
- Item 10 covers the hosting provider and the country where the data sits (section 7).

### Language

- **Required**: the information must be "en un lenguaje claro, sencillo y de fácil comprensión" (art. 12 LOPDP) and "fácilmente accesible y fácil de entender" (art. 10 letter c LOPDP).
- **Required for services minors may use**: wording suited to their age (art. 19 RGLOPDP; section 8).
- **Optional**: other languages.
  The law says the information is given "de preferencia propendiendo a que pueda ser accesible en la lengua de su elección" (art. 12 LOPDP), and that for indigenous peoples and nationalities "se procurará" processing in their ancestral languages (Disposición General Novena LOPDP).
  Both are aims, not duties.
- **Unclear**: the LOPDP and the RGLOPDP do not name Spanish.
  The only express "en español" found is in the SPDP's legitimate-interest norm (arts. 4.4, 6 and 9 of [Res. 0041][ro177]).
  **Reading**: because the site is in Spanish and its audience is in Quito, a Spanish notice is what "fácil de entender" requires here; an English-only notice would not meet it.

## 5. Rights of a Member, and the deadlines

### Required

| Right | What it is | Deadline for the responsable | Source |
|---|---|---|---|
| Access | All their data and the art. 12 information, free, with no reason given | "plazo de quince (15) días" | art. 13 LOPDP |
| Rectification and updating | Correction of inaccurate or incomplete data | 15 days, and tell any recipient in the same period | art. 14 LOPDP |
| Deletion | Erasure when, among other cases, consent is withdrawn, the purpose is fulfilled or retention has expired | 15 days from the request, free | art. 15 LOPDP |
| Opposition | Refusal of processing in the listed cases, including direct marketing | 15 days | art. 16 LOPDP |
| Portability | Their data in a "formato compatible, actualizado, estructurado, común, ínter-operable y de lectura mecánica", or sent to another responsable | Answer in 15 working days, deliver within 30 | art. 17 LOPDP; art. 5 of [Res. 2026-0051][res-2026-0051] |
| Suspension | Processing paused while accuracy or an opposition is being checked | Not stated | art. 19 LOPDP |
| Not being subject to automated decisions | Explanation and challenge of decisions with legal effects | Not stated | art. 20 LOPDP |
| Any request or complaint | Sent free, by physical or digital means the responsable provides | "término de diez (10) días para contestar afirmativa o negativamente, notificar y ejecutar" | art. 62 LOPDP |

- All of it is free: access and deletion say so (arts. 13 and 15 LOPDP), and no entity may charge for giving a person information based on their own data (Disposición General Octava LOPDP).
- The rights cannot be waived: "Los derechos del titular son irrenunciables. Será nula toda estipulación en contrario" (art. 24 LOPDP).
- The responsable must provide channels, "preferentemente, herramientas o canales informáticos simplificados" (art. 12 RGLOPDP).
- The requester must prove they are the titular or the legal representative (art. 12 RGLOPDP).
- If a request is unclear, the responsable may ask for clarification once, within 5 working days of receiving it, and the titular has 10 working days to reply (art. 14 RGLOPDP).
- Every request and how it was handled must be recorded (art. 15 RGLOPDP).
- If the responsable does not answer in time or refuses, the titular may complain to the SPDP (art. 64 LOPDP; art. 16 RGLOPDP).
  Not handling a request, handling it late or refusing it without justification is a minor infraction (art. 67 numeral 1 LOPDP).
- Deletion means making the data permanently unreadable or unrecognisable: the responsable implements "métodos y técnicas orientadas a eliminar, hacer ilegible, o dejar irreconocibles de forma definitiva y segura los datos personales" (art. 15 LOPDP).
  Once the purpose is fulfilled the responsable must delete, block or anonymise (art. 9 RGLOPDP).
- Portability applies to this site because the processing is automated and, if consent is the basis, consent-based; one condition is enough (art. 17 LOPDP; art. 7 of [Res. 2026-0051][res-2026-0051]).
  It covers the data the Member provided and data observed from their activity, not data the responsable inferred (arts. 4 and 6 of [Res. 2026-0051][res-2026-0051]).
  Responsables have nine months from that resolution's entry into force to adapt (Disposición Transitoria of [Res. 2026-0051][res-2026-0051]).

### Limits on deletion and the other rights

Rectification, deletion, opposition and portability do not proceed when, among other cases, the data is needed for a legal or contractual obligation, for the defence of claims, "para ejercer el derecho a la libertad de expresión y opinión", or when third parties' rights would be harmed and the responsable shows it in the reply (art. 18 LOPDP).

**Reading** for the map's "Privacy and leaving":

- A Member who asks to leave must have their email address and username erased or made unrecognisable within the deadline.
- Anonymised data is outside the law "en tanto no sea posible identificar a su titular" (art. 2 letter c LOPDP).
  Keeping a Problem or Solution without any link to the Member is therefore compatible with deletion, provided the text itself does not identify them.
- **Unverified**: the conditions the SPDP sets for valid anonymisation, because Res. `SPDP-SPD-2025-0030-R` could not be retrieved.

### Optional

- A self-service page where a Member sees, corrects, exports and deletes their data.
  The regulation prefers digital channels but does not prescribe a form (art. 12 RGLOPDP).

### Unclear

- **10 or 15 days.**
  The articles on each right give a "plazo" of 15 days, while art. 62 LOPDP gives a "término" of 10 days for any request "relacionadas con el ejercicio de sus derechos".
  In Ecuadorian administrative law a "término" counts working days and a "plazo" calendar days; **Unverified** here, because the Código Orgánico Administrativo was not read.
  **Reading**: answering and executing within 10 working days satisfies both.
- The regulation says a request states the titular's full name and identity-card or passport number and attaches proof of identity (art. 13 RGLOPDP), which the site never collects.
  **Reading**: a request made from the Member's own logged-in session proves control of the login identifier; whether the SPDP accepts that instead of an identity document is not stated anywhere read.

## 6. Registration, records, officer, impact assessment, security and breaches

### Registro Nacional de Protección de Datos Personales

- **Required by the text**: the responsable "deberá reportar y mantener actualizada la información" before the SPDP on each database or processing: its identification, the responsable's and encargado's name, legal address and contact, the purpose, the nature of the data, the recipients, the means used to honour the law, the security measures and the retention period (art. 51 and art. 47 numeral 12 LOPDP).
- The report is due "dentro del término de diez días contados a partir del día siguiente al inicio del tratamiento", separately for each database or processing, and it does not include the personal data itself (arts. 85 and 86 RGLOPDP).
- Not registering, or not keeping the entry current, is a serious infraction (art. 68 numerals 10 and 11 LOPDP).
- No exemption by size appears in arts. 51 LOPDP or 84 to 86 RGLOPDP.
- **Unclear: whether the registry is operating.**
  The regulation leaves the reporting process to the SPDP (art. 85 RGLOPDP).
  In January 2026 the SPDP gave its technology unit up to twelve months "a partir de la vigencia" of the transfers norm to implement "el Registro Nacional de Datos Personales y el portal electrónico correspondiente" (Disposición Transitoria Cuarta of [Res. 2026-0004][res-2026-0004]).
  The SPDP's services portal, [SISPDP][sispdp], is a script-rendered application that could not be read as a page; its code contains forms for registering a data protection officer, for a special representative of foreign operators, for a breach notification and for a "Declaración del Registro de Actividades de Tratamiento (RAT)", and no form for registering a database was identified.
  **Unverified**: that no such form exists; check the portal, or ask the SPDP, before the first Member is stored.

### Record of processing activities (RAT)

- A responsable with 100 or more workers keeps a written or electronic record of its processing activities: contacts, purposes, categories of recipients, categories of titulares and data, profiling, transfers abroad, legal bases, retention periods and a general description of the security measures (art. 38 RGLOPDP).
- **Very probably required here**: the duty extends to a smaller responsable when any one of three conditions holds, one of which is that "No se trate de un tratamiento ocasional" (art. 39 RGLOPDP).
  A login system is not occasional processing.
- In a 2026 consultation the SPDP described the RAT duty as depending on "una nómina de cien (100) o más trabajadores" without mentioning art. 39 ([Oficio SPDP-IRD-2026-0064-O][cons-0064]).
  The regulation's text prevails over a non-binding consultation, and a one-page record costs little, so keeping one is the safe course.
- The record is not filed; it is shown to the SPDP on request (art. 38 RGLOPDP).

### Data protection officer (delegado de protección de datos personales)

- **Required only when a trigger applies.**
  The law's cases are: the public sector; activities that need "un control permanente y sistematizado por su volumen, naturaleza, alcance o finalidades"; large-scale processing of special categories of data; and non-secret national security data (art. 48 LOPDP).
- The SPDP added fourteen activities that force a designation, for those "que tuvieren por objeto o que se dedicaren, de forma habitual" to them, "aun cuando no persiguieren fin de lucro" (art. 10 of [Res. 0028][res-0028]).
  Two could be argued to touch a community site: "cualquier otra institución que trate datos de menores de edad aunque no lo hiciere dentro del ámbito educativo" (10.1) and private legal persons that offer "servicios de ... tecnologías de la información" (10.13).
- The SPDP has said the list applies only to someone whose object or habitual activity is the listed one, so processing minors' data incidentally does not trigger it ([Oficio SPDP-IRD-2025-0180-O][cons-0180]).
- The SPDP has also said that continuous or recurring processing of "datos personales identificativos y de contacto" does not by itself amount to "control permanente y sistematizado": permanence and systematisation must both be present and must be explained by volume, nature, scope or purposes ([Oficio SPDP-IRD-2026-0004-O][cons-0004]).
  Those consultations state that they are non-binding technical opinions.
- **Reading**: on those sources a catalogue that stores an email address and a username, and is not aimed at minors, is not obliged to designate an officer, subject to the large-scale question below.
- If an officer is required, it must be a natural person with a third-level degree in law, information systems, communication or technology and five years of professional experience (art. 55 RGLOPDP), may be an external contractor (art. 49 RGLOPDP), and must be registered with the SPDP within 15 working days of designation (art. 5 of [Res. 0028][res-0028]).
  Not designating one when required is a serious infraction (art. 68 numeral 12 LOPDP).
- **Optional**: designating one voluntarily as good practice (art. 52 RGLOPDP).

### The "gran escala" score: the main open question

The SPDP's large-scale norm makes a score binding for three effects: a prior impact assessment, the mandatory designation of an officer, and inclusion in the RAT (art. 12 of [Res. 2026-0005][res-2026-0005]).
A processing is large-scale when the score is 6 or more (art. 10 of the same resolution).
The score adds six variables (arts. 8 and 9):

| Variable | Scale | Likely value for the site |
|---|---|---|
| Titulares in 12 months | Up to 1,000: 1; up to 10,000: 2; up to 100,000: 3; more: 4 | 1 at first |
| Data types per titular | Up to 10: 0.5; 11 to 30: 1; 31 to 100: 2; more: 3 | 0.5 |
| Categories | Basic only: 0.5; one special category: 2; more, or vulnerable groups: 3 | 0.5 |
| Frequency | One-off: 0.5; periodic or recurring: 1; continuous or real time: 2 | 1 or 2 |
| Permanence | Occasional: 0.5; under three years: 1; three years or more: 2 | 1, then 2 |
| Geographic scope | Local (one province, canton or city): 1; national: 2; global or cross-border: 3 | 1, 2 or 3 |

- **Reading**: the most favourable reading gives 1 + 0.5 + 0.5 + 1 + 1 + 1 = 5, below the threshold.
  The same site reaches 6 if its frequency is classed as "continua", or once it has run for three years, or if Members come from more than one city; it reaches 7 or more if hosting in the United States makes the scope "transfronterizo".
- The resolution itself says that low-magnitude processing, "hasta 1.000 titulares, 10 tipos de datos y datos no sensibles", does not ordinarily reach 6 "aun cuando el tratamiento fuere prolongado o de alcance nacional" (art. 11.2 of [Res. 2026-0005][res-2026-0005]).
  That states the SPDP's intent, but the arithmetic of art. 8 does not always produce it.
- Large-scale status would also bring an internal or external audit every twelve months and an annual compliance report kept for five years (arts. 17 and 18 of [Res. 2026-0005][res-2026-0005]).
- Processing is large-scale directly, without the score, when it is the "tratamiento sistemático de datos personales de niñas, niños y adolescentes" in digital services "dirigidos a estos grupos" (art. 14 of [Res. 2026-0005][res-2026-0005]).
- **Unclear**: how the SPDP classifies the frequency and geographic scope of an ordinary website with a login.
  The responsable may put the question to the SPDP, whose answer binds the one who asked (art. 53 RGLOPDP).

### Risk analysis and impact assessment

- **Required**: a risk, threat and vulnerability analysis using a methodology that considers the particulars of the processing, the parties, and the categories and volume of data (art. 40 and art. 47 numeral 5 LOPDP).
  Not using one is a serious infraction (art. 68 numeral 4 LOPDP).
  The SPDP publishes a guide for it ([Guías SPDP][spdp-guias]).
- **Required only in some cases**: an impact assessment, when the processing is likely to carry a high risk, when the SPDP asks, in the three cases of art. 42 LOPDP (systematic automated evaluation with legal effects, large-scale special categories or criminal data, large-scale observation of public areas), or when the score above reaches 6.
  When mandatory it is done before processing starts and is filed with the SPDP (art. 42 LOPDP; art. 32 RGLOPDP).
  In doubt, the responsable may ask the SPDP, which must answer within 5 working days (art. 31 RGLOPDP).

### Security and data protection by design

- **Required**: technical and organisational measures proportionate to the data and the risk, reviewed continuously, with evidence that they mitigate the identified risks (art. 37 LOPDP).
- **Required**: data protection by design and by default (art. 39 LOPDP); not implementing it is a minor infraction (art. 67 numeral 2 LOPDP).
- **Optional**: the examples the law gives, such as pseudonymisation and encryption, and adherence to international standards or codes of conduct (art. 37 LOPDP).

### Breach notification

- **Required**: notify the SPDP of a "vulneración de la seguridad", meaning an incident affecting confidentiality, availability or integrity (art. 4 LOPDP).
  Art. 43 LOPDP, as amended in 2026, reads: the responsable "deberá notificar la vulneración de la seguridad de los datos personales a la Autoridad de Protección de Datos Personales, al organismo de regulación y control competente, y, para efectos informativos y de coordinación técnica para la gestión y mitigación de incidentes, al CSIRT correspondiente, tan pronto sea posible, y a más tardar en el término de cinco (5) días después de que haya tenido constancia de ella, a menos que sea improbable que dicha violación de la seguridad constituya un riesgo para los derechos y las libertades de las personas físicas" ([RO 290, p. 60][ro290]).
  A later notification must explain the delay (same article).
- The "unlikely to be a risk" exception is narrow: a risk exists whenever data was destroyed or made unavailable, altered, lost from the responsable's control, or accessed or disclosed without authorisation (art. 24 RGLOPDP).
- The notification goes through the SPDP's portal (arts. 8 and 12 of [Res. 2026-0040][res-2026-0040], [SISPDP][sispdp]) and states the nature of the breach, the titulares affected, the systems, the presumed cause, the volume and types of data, the measures taken and the risk assessment (art. 26 RGLOPDP).
- **Required**: notify the affected Members "sin dilación", within three working days of knowing of the risk, when the breach carries a risk to their fundamental rights (art. 46 LOPDP), in clear and simple language (art. 28 RGLOPDP), by the usual channel such as email or a notice on the site (art. 10 of [Res. 2026-0040][res-2026-0040]).
- The encargado, here the hosting provider, must tell the responsable within two days of learning of a breach (art. 43 LOPDP; art. 11 of [Res. 2026-0040][res-2026-0040]).
- Failing to notify the SPDP or the titulares is a serious infraction (art. 68 numerals 7 and 8 LOPDP).
- **Unclear**: which body is "el organismo de regulación y control competente" and which is "el CSIRT correspondiente" for a private community website.
  Before the 2026 amendment the second recipient was the telecommunications regulator, ARCOTEL (original art. 43 LOPDP, [RO 459][lopdp-ro]; art. 24 RGLOPDP still names it).

## 7. Hosting outside Ecuador

### Required

- The law still applies in full: its territorial scope follows the responsable's domicile, not the server (art. 3 LOPDP).
- **A written contract with the hosting provider as encargado.**
  The encargado's processing "deberá estar regulado por un contrato" that makes it act only on the responsable's instructions, not use the data for other purposes and not pass it on (art. 34 LOPDP).
  The contract states the object, duration, nature, purpose, categories of data, the titulares and the encargado's obligations (art. 41 RGLOPDP).
  Subcontracting must be provided for in that contract or authorised in writing (art. 45 RGLOPDP).
  At the end of the service the data is returned or destroyed (art. 34 LOPDP; art. 46 RGLOPDP).
- Not signing such a contract is a serious infraction, and choosing an encargado without sufficient guarantees is a minor one (art. 68 numeral 9 and art. 67 numeral 4 LOPDP).
- **Tell Members.**
  The art. 12 notice must cover "Las transferencias o comunicaciones, nacionales o internacionales" with recipients and safeguards (art. 12 numeral 10 LOPDP), and the registry entry lists the encargado (art. 51 LOPDP).
  **Reading**: the notice should name the provider and say the data is stored in the United States.

### Why the international-transfer chapter probably does not apply to hosting

- The law says access by an encargado to provide a service to the responsable "No se considerará transferencia o comunicación" (art. 34 LOPDP).
- The SPDP's transfers norm repeats it: "el encargo de tratamiento no constituye una transferencia ni comunicación de datos personales", and for that reason the controller-to-processor model clauses of the Red Iberoamericana "no son aplicables en la República del Ecuador" (art. 23 of [Res. 2026-0004][res-2026-0004]).
- Sevalla is operated by Kinsta Inc., runs on Oracle Cloud Infrastructure, serves traffic through Cloudflare, and states that a Data Processing Addendum "is part of your agreement" ([Sevalla security overview][sevalla-security]).
  **Reading**: Sevalla acts as an encargado, so storing Member data there is a processor relationship, not an international transfer.
- **Unverified**: that the Kinsta Data Processing Addendum contains what art. 34 LOPDP and art. 41 RGLOPDP require; its text was not read.

### What would apply if something were a transfer

This matters if Member data is ever communicated to another responsable abroad, for example an identity provider or an analytics service that uses the data for its own purposes.

- A transfer abroad is free only to countries or organisations the SPDP has declared adequate (art. 56 LOPDP; art. 71 RGLOPDP).
  No adequacy resolution appears on the SPDP's [resolutions page][spdp-res]; the only standing recognition is for the member states of the Comunidad Andina (art. 59 of [Res. 2026-0004][res-2026-0004]).
  The United States is not covered.
- Otherwise the transfer needs "garantías adecuadas" in a binding instrument (art. 57 LOPDP), such as the controller-to-controller model clauses the SPDP adopted (arts. 20 and 22 of [Res. 2026-0004][res-2026-0004]), or prior authorisation by the SPDP (art. 59 LOPDP; art. 77 RGLOPDP).
- Exceptionally it may rest on the titular's explicit consent after being told of the risks, or on being necessary to perform a contract with the titular (art. 60 numerals 2 and 4 LOPDP).
- International transfers are registered beforehand in the national registry (art. 59 LOPDP; art. 78 RGLOPDP), and those made under adequacy or safeguards are reported to the SPDP in a consolidated annual report in the first quarter (art. 64 of [Res. 2026-0004][res-2026-0004]).
- Supporting documents are kept for at least three years (art. 4 of [Res. 2026-0004][res-2026-0004]).

### Unclear

- The regulation's chapter on transfers to third parties says "La transferencia o comunicación de datos personales a un tercero o encargado requerirá el consentimiento del titular" unless the data is dissociated or strongly encrypted (art. 21 RGLOPDP), which sits badly with art. 34 LOPDP and with the SPDP's own art. 23.
  **Reading**: the law and the later SPDP norm control, but the wording is a reason to name the hosting provider in the notice the Member accepts.
- Whether hosting abroad makes the processing "transfronterizo" for the large-scale score (section 6).
- A provider that sends login emails would be a second encargado and needs the same contract.
  Logging in through a third party's identity service would instead involve a separate responsable.
  Both depend on the login method, which another ticket of the map decides.

## 8. Minors

### Required

- **Under 15**: processing their data requires the consent of the legal representative (art. 19 RGLOPDP; art. 5 RGLOPDP).
  Children and adolescents under 15 also need their representative to exercise their rights (art. 24 LOPDP).
- **From 15 to 17**: the adolescent may give their own "consentimiento explícito", "siempre que se les especifique con claridad sus fines" (art. 21 LOPDP).
  The responsable must give the information "en un lenguaje sencillo propio de su edad" (art. 19 RGLOPDP).
  They exercise their rights directly, and a representative cannot revoke consent the adolescent gave (art. 24 LOPDP; art. 19 RGLOPDP).
- The basis for a minor's data is therefore consent, whatever basis is used for adults.
- For products or services "dirigidos, utilizados o que pudieran ser utilizados por niñas, niños y adolescentes", the art. 12 information is given to the legal representative (art. 12 LOPDP).
- Consent can never undermine the child's best interests; if it does, it is invalid (art. 20 RGLOPDP).
- Minors' data may not be used for direct marketing under legitimate interest (art. 11.2 of [Res. 0041][ro177]).

### Optional

- Limiting Members to people aged 15 or over, or 18 or over, by a declaration at first login.
  **Reading**: 15 is the age at which the law lets a person consent alone, so a 15+ rule removes the need for parental consent; nothing in the law requires a site to admit minors.
- Keeping the site clearly not "dirigido" at minors, which keeps it outside the direct large-scale case and the officer triggers for minors' data (art. 14 of [Res. 2026-0005][res-2026-0005]; art. 10 of [Res. 0028][res-0028]).

### Unclear

- **How to verify age or a representative's consent.**
  No method is prescribed in the LOPDP, the RGLOPDP or the SPDP norms read; the regulation only says the representative must be "debidamente acreditado ante el responsable" (art. 5 RGLOPDP).
  Whether a self-declared age is enough is not stated.
- Whether a general-audience site that an adolescent "pudiera" use must address its notice to legal representatives (art. 12 LOPDP, last paragraph), when it asks Members to declare they are 15 or older.

## 9. What could not be verified, in one place

- That art. 43 is the only amendment to the LOPDP, and that the RGLOPDP is unamended (section 1).
- The Registro Oficial publication dates, and so the entry into force, of Res. 2026-0004, 2026-0005, 2026-0040 and 2026-0051 (section 1).
- The text of Res. `SPDP-SPD-2025-0030-R` on anonymisation and elimination (sections 1 and 5).
- Whether the Registro Nacional de Protección de Datos Personales accepts registrations today (section 6).
- How the "gran escala" score applies to a small website with a login, which decides whether an officer, an impact assessment and yearly audits are mandatory (section 6).
- Which sector regulator and which CSIRT receive a breach notification from a private website (section 6).
- How a fine is computed for an operator without turnover (section 2).
- Whether the 10-day "término" or the 15-day "plazo" governs requests, and how each is counted (section 5).
- Whether the Kinsta Data Processing Addendum meets art. 34 LOPDP and art. 41 RGLOPDP (section 7).
- How age and parental consent are to be verified (section 8).
- The SPDP's two guides (risk management, and data protection by design and by default) and the absolved consultations other than the three cited were not read in full.

The first six can be put to the SPDP directly: it answers consultations, and its answer on officer designation binds the one who asks (art. 53 RGLOPDP; [consultas absueltas][spdp-consultas]).

## Sources

Primary legal texts:

- [Ley Orgánica de Protección de Datos Personales, Registro Oficial, Quinto Suplemento No. 459, 26 May 2021 (facsimile hosted by FAOLEX)][lopdp-ro].
- [Transcription of the LOPDP used for reading (Universidad de las Fuerzas Armadas ESPE)][lopdp-text].
- [Reglamento General de la LOPDP, Decreto Ejecutivo 904, Registro Oficial, Tercer Suplemento No. 435, 13 November 2023 (facsimile hosted by the SPDP)][rglopdp-spdp].
- [Transcription of the RGLOPDP used for reading (ESPOL repository)][rglopdp-text].
- [Ley Orgánica para el Fortalecimiento de la Ciberseguridad, Registro Oficial, Quinto Suplemento No. 290, 22 May 2026 (Corte Constitucional archive)][ro290].

Superintendencia de Protección de Datos Personales:

- [Resolutions index][spdp-res], [Marco Normativo][spdp-marco], [guides][spdp-guias], [absolved consultations][spdp-consultas], [SISPDP services portal][sispdp].
- [Res. SPDP-SPD-2025-0024-R, application of the LOPDP to transfers][res-0024].
- [Res. SPDP-SPD-2025-0028-R, Reglamento del Delegado de Protección de Datos Personales][res-0028].
- [Res. SPDP-SPD-2025-0041-R, legitimate interest, in Registro Oficial Suplemento No. 177, 3 December 2025, pp. 44 to 54][ro177].
- [Res. SPDP-SPD-2026-0003-R, family or domestic activities][res-2026-0003].
- [Res. SPDP-SPD-2026-0004-R, national and international transfers][res-2026-0004].
- [Res. SPDP-SPD-2026-0005-R, large-scale processing][res-2026-0005].
- [Res. SPDP-SPD-2026-0040-R, breach notifications][res-2026-0040].
- [Res. SPDP-SPD-2026-0051-R, portability][res-2026-0051].
- [Res. SPDP-SPD-2026-0054-R, approving the 2026 evaluation of the LOPDP][res-2026-0054], and [the evaluation report][informe-2026].
- [Oficio SPDP-IRD-2025-0180-O, officer designation and minors' data][cons-0180].
- [Oficio SPDP-IRD-2026-0004-O, "control permanente y sistematizado"][cons-0004].
- [Oficio SPDP-IRD-2026-0064-O, record of processing activities and the officer][cons-0064].

Hosting provider:

- [Sevalla security overview][sevalla-security].

[lopdp-ro]: https://faolex.fao.org/docs/pdf/ecu213345.pdf
[lopdp-text]: https://usgn.espe.edu.ec/wp-content/uploads/2025/06/LEY-ORGANICA-DE-PROTECCION-DE-DATOS-PERSONALES.pdf
[rglopdp-spdp]: https://www.spdp.gob.ec/wp-content/uploads/2026/09/03-Reglamento-General-de-la-Ley-Organica-de-Proteccion-de-Datos-Personales-2023.pdf
[rglopdp-text]: https://www.dspace.espol.edu.ec/bitstream/123456789/58917/3/REGLAMENTO%20DE%20LA%20LEY%20ORG%C3%81NICA%20DE%20PROTECCI%C3%93N%20DE%20DATOS%20PERSONALES.pdf
[ro290]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/eyJjYXJwZXRhIjoicm8iLCJ1dWlkIjoiYTU2YzBiOTQtNzU3ZC00YzQ3LTk2NTItMTJiNjFkZGZiMDQzLnBkZiJ9
[ro177]: https://esacc.corteconstitucional.gob.ec/storage/api/v1/10_DWL_FL/eyJjYXJwZXRhIjoicm8iLCJ1dWlkIjoiMjdjZjI1NGYtMjZiZS00ZDYzLWIxMjEtOTJlMTE4NGU1ZmM3LnBkZiJ9
[spdp-res]: https://www.spdp.gob.ec/resoluciones/
[spdp-marco]: https://www.spdp.gob.ec/marco-normativo/
[spdp-guias]: https://www.spdp.gob.ec/docs/guias/
[spdp-consultas]: https://www.spdp.gob.ec/docs/consultas-absueltas/
[sispdp]: https://servicios.spdp.gob.ec/
[res-0024]: https://www.spdp.gob.ec/wp-content/uploads/2026/11/24.01.01-SPSP-SPD-2025-0024-R-Normativa-General-Aplicacion-de-la-LOPDP-y-su-Reglamento55-signed.pdf
[res-0028]: https://www.spdp.gob.ec/wp-content/uploads/2026/11/28.01.01-SPSP-SPD-2025-0028-R-Reglamento-Delegado-de-Proteccion-de-Datos-Personales-signed.pdf
[res-2026-0003]: https://www.spdp.gob.ec/wp-content/uploads/2026/08/03.01.01-SPSP-SPD-2026-0003-R-Norma-general-para-el-tratamiento-en-actividades-familiares-o-domesticas-signed.pdf
[res-2026-0004]: https://www.spdp.gob.ec/wp-content/uploads/2026/12/SPDP-SPD-2026-0004-R.pdf
[res-2026-0005]: https://www.spdp.gob.ec/wp-content/uploads/2026/08/Resolucion0005.pdf
[res-2026-0040]: https://www.spdp.gob.ec/wp-content/uploads/2026/10/SPDP-SPD-2026-0040-r.pdf
[res-2026-0051]: https://www.spdp.gob.ec/wp-content/uploads/2026/11/51.01.01-SPDP-SPD-2026-0051-Normativa-General-que-Regula-la-Forma-de-Portabilidad-de-Datos-Personales-signed.pdf
[res-2026-0054]: https://www.spdp.gob.ec/wp-content/uploads/2026/12/54.01-SPDP-SPD-2026-0054-R-Aprobacion-del-informe-de-evaluacion-y-revision-LOPDP-signed-1.pdf
[informe-2026]: https://www.spdp.gob.ec/wp-content/uploads/2026/12/28112026_085015_Informe_EvaluaciOn_LOPDP-2026-signed.pdf
[cons-0180]: https://www.spdp.gob.ec/docs/consultas-absueltas/2025-2/oficio-n-spdp-ird-2025-0180-o/
[cons-0004]: https://www.spdp.gob.ec/docs/consultas-absueltas/2026-2/oficio-n-spdp-ird-2026-0004-o/
[cons-0064]: https://www.spdp.gob.ec/docs/consultas-absueltas/2026-2/oficio-n-spdp-ird-2026-0064-o/
