//! The emails to the **Operator** (spec #202). They are product copy, so they are Spanish, and
//! plain text, as the **Login code** email is.

use domain::members::application::OperatorEmail;
use domain::problems::{PostKind, PostingCap};
use domain::reports::{Report, ReportCap, ReportReason, Reported, ReportedPost};
use time::{Duration, OffsetDateTime, UtcOffset};

/// An email to the Operator as the adapter writes it.
pub(super) struct Written {
    pub(super) subject: String,
    pub(super) body: String,
    /// Where the Operator's answer goes, when someone other than the site should get it.
    pub(super) reply_to: Option<String>,
}

pub(super) fn write(email: &OperatorEmail) -> Written {
    match email {
        OperatorEmail::Test => Written {
            subject: "Prueba del correo al Operador".to_owned(),
            body: "Este es un correo de prueba de Problem Repository. Lo envió el comando \
                   `backend operator email-test` para comprobar que los reportes y los avisos \
                   del sitio llegan a este buzón. No hace falta responderlo."
                .to_owned(),
            reply_to: None,
        },
        OperatorEmail::Report {
            report,
            reported,
            fills_site_cap,
        } => Written {
            subject: report_subject(report, reported),
            body: format!(
                "{}{}",
                fills_site_cap.map(site_cap_warning).unwrap_or_default(),
                report_body(report, reported)
            ),
            reply_to: report
                .reply_address()
                .map(|address| address.as_str().to_owned()),
        },
        OperatorEmail::PostingCapFilled { kind, number, cap } => Written {
            subject: match kind {
                PostKind::Problem => "El sitio llegó a su límite de problemas",
                PostKind::Solution => "El sitio llegó a su límite de soluciones",
            }
            .to_owned(),
            body: posting_cap_warning(*kind, *number, *cap),
            reply_to: None,
        },
        OperatorEmail::UploadCapFilled { cap } => Written {
            subject: "El sitio llegó a su límite de fotos".to_owned(),
            body: upload_cap_warning(*cap),
            reply_to: None,
        },
        OperatorEmail::CommentingCapFilled { number, cap } => Written {
            subject: "El sitio llegó a su límite de comentarios".to_owned(),
            body: commenting_cap_warning(*number, *cap),
            reply_to: None,
        },
    }
}

/// Tells the Operator that uploading pictures is closed for everyone until the window rolls
/// over, that everything else stays open, and what they can do if it is abuse.
fn upload_cap_warning(cap: PostingCap) -> String {
    format!(
        "AVISO: el sitio llegó a su límite de {limit} fotos subidas {window}, contando las \
         fotos de los problemas, las imágenes de las soluciones y las fotos de perfil. Nadie \
         puede subir otra hasta que pase ese plazo; publicar, leer y reportar siguen abiertos.\n\
         \n\
         Si es un abuso, puedes bloquear a un Miembro con `backend member block`.\n",
        limit = cap.limit(),
        window = within(cap.window()),
    )
}

/// Tells the Operator that with the **Comment** numbered `number` commenting is closed for everyone
/// until the window rolls over, that everything else stays open, and what they can do if it is
/// abuse.
fn commenting_cap_warning(number: i64, cap: PostingCap) -> String {
    format!(
        "AVISO: con el comentario {number} el sitio llegó a su límite de {limit} comentarios \
         {window}, contando las respuestas. Nadie puede escribir otro hasta que pase ese plazo; \
         publicar, leer y reportar siguen abiertos.\n\
         \n\
         Si es un abuso, puedes ocultar un comentario con `backend comment hide` y bloquear a un \
         Miembro con `backend member block`.\n",
        limit = cap.limit(),
        window = within(cap.window()),
    )
}

/// Tells the Operator that posting the kind of the post numbered `number` is closed for everyone
/// until the window rolls over, and what they can do if it is abuse.
fn posting_cap_warning(kind: PostKind, number: i64, cap: PostingCap) -> String {
    let limit = cap.limit();
    let window = within(cap.window());
    match kind {
        PostKind::Problem => format!(
            "AVISO: con el Problema {number} el sitio llegó a su límite de {limit} problemas \
             {window}. Nadie puede publicar otro problema hasta que pase ese plazo; leer y \
             reportar siguen abiertos.\n\
             \n\
             Si es un abuso, puedes ocultar un problema con `backend problem hide` y bloquear a \
             un Miembro con `backend member block`.\n"
        ),
        PostKind::Solution => format!(
            "AVISO: con la Solución {number} el sitio llegó a su límite de {limit} soluciones \
             {window}. Nadie puede publicar otra solución hasta que pase ese plazo; publicar \
             problemas, leer y reportar siguen abiertos.\n\
             \n\
             Si es un abuso, puedes ocultar una solución con `backend solution hide` y bloquear \
             a un Miembro con `backend member block`.\n"
        ),
    }
}

/// The subject names what was reported by its kind and number, and puts the personal data reason
/// first so it stands out in the inbox: it is the one with a legal clock.
fn report_subject(report: &Report, reported: &Reported) -> String {
    let prefix = match report.reason() {
        ReportReason::PersonalData => "[Datos personales] ",
        _ => "",
    };
    let of_it = match reported {
        Reported::Post(post) => match post.id.kind {
            PostKind::Problem => "del Problema",
            PostKind::Solution => "de la Solución",
        },
        Reported::Comment(_) => "del comentario",
    };
    format!("{prefix}Reporte {of_it} {}", reported.number())
}

/// The body says where what was reported is, and of a **Comment** the command that hides it, and
/// never what it says. What the person wrote comes last, so that nothing they type can pass for a
/// line of the site's.
fn report_body(report: &Report, reported: &Reported) -> String {
    let reason = reason_as_the_form_asks_it(report.reason());
    let received = received(report.received_at());
    let reply = match report.reply_address() {
        Some(address) => format!(
            "{}. Si respondes a este correo, tu respuesta le llega a esa dirección.",
            address.as_str()
        ),
        None => "no dejó correo, así que no se le puede responder.".to_owned(),
    };
    let text = if report.text().is_empty() {
        "(no escribió nada)"
    } else {
        report.text()
    };
    let (what, addresses, command) = match reported {
        Reported::Post(post) => (the_post(post), address_line(post), String::new()),
        Reported::Comment(comment) => (
            format!(
                "el comentario {}, en {},",
                comment.number,
                the_post(&comment.post)
            ),
            format!(
                "Comentario: {}\n{}",
                comment.address,
                address_line(&comment.post)
            ),
            format!(
                "Para ocultarlo: `backend comment hide --number {} --reason {}`\n",
                comment.number,
                report.reason().name()
            ),
        ),
    };
    format!(
        "Alguien reportó {what} de Problem Repository.\n\
         \n\
         Motivo: {reason}\n\
         Recibido: {received}\n\
         {addresses}\
         Correo de quien reporta: {reply}\n\
         {command}\
         \n\
         Lo que escribió:\n\
         {text}\n"
    )
}

/// The post by its kind and number: "el Problema 12".
fn the_post(post: &ReportedPost) -> String {
    match post.id.kind {
        PostKind::Problem => format!("el Problema {}", post.number),
        PostKind::Solution => format!("la Solución {}", post.number),
    }
}

/// The line that gives the address of the post's page.
fn address_line(post: &ReportedPost) -> String {
    let label = match post.id.kind {
        PostKind::Problem => "Problema",
        PostKind::Solution => "Solución",
    };
    format!("{label}: {}\n", post.address)
}

/// Heads the email of the **Report** that fills a site-wide cap, the last one emailed until
/// the window rolls over, so the Operator is warned once and knows where the rest are.
fn site_cap_warning(cap: ReportCap) -> String {
    let window = within(cap.window());
    format!(
        "AVISO: con este reporte el sitio llegó a su límite de {limit} reportes {window}. \
         Los reportes que lleguen después se guardan, pero no se envían por correo hasta que \
         pase ese plazo. Para leerlos, usa `backend report list --since AAAA-MM-DD`.\n\
         \n",
        limit = cap.limit()
    )
}

/// A cap's window as the warnings say it: "en una hora", "en 24 horas".
fn within(window: Duration) -> String {
    match window.whole_hours() {
        1 => "en una hora".to_owned(),
        hours => format!("en {hours} horas"),
    }
}

/// The reason in the words the **Report** form offers it, so the Operator reads what the
/// person picked.
const fn reason_as_the_form_asks_it(reason: ReportReason) -> &'static str {
    match reason {
        ReportReason::PersonalData => "Contiene datos personales míos o de otra persona",
        ReportReason::SpamOrAdvertising => "Es spam o publicidad",
        ReportReason::OffensiveOrIllegal => "Es ofensivo o ilegal",
        ReportReason::Other => "Otro",
    }
}

/// When the **Report** was received, to the minute, in UTC: the server keeps no time zone
/// for the Operator, and naming UTC leaves no doubt.
fn received(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute()
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use domain::comments::COMMENT_CAPS;
    use domain::images::IMAGE_UPLOAD_CAPS;
    use domain::problems::{PostId, PostingCaps};
    use domain::reports::{ReportedComment, TypedReport};
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;

    const ADDRESS: &str = "https://problemas.example.test/problemas/12-falta-alumbrado";

    fn report_email(reason: &str, text: &str, reply_address: &str) -> OperatorEmail {
        let problem = numbered_12(PostId::problem(Uuid::nil()), ADDRESS);
        report_email_about(Reported::Post(problem), (reason, text, reply_address))
    }

    /// The post `id`, numbered 12, whose page is at `address`.
    fn numbered_12(id: PostId, address: &str) -> ReportedPost {
        ReportedPost {
            id,
            number: 12,
            address: address.to_owned(),
        }
    }

    /// The email of a **Report** about `reported`.
    fn report_email_about(
        reported: Reported,
        (reason, text, reply_address): (&str, &str, &str),
    ) -> OperatorEmail {
        let typed = TypedReport {
            reason,
            text,
            reply_address,
        };
        let received_at = datetime!(2026-12-12 14:03:59 -3);
        let client = "203.0.113.7".to_owned();
        let report = Report::new(reported.subject(), typed, client, received_at);
        OperatorEmail::Report {
            report: report.unwrap(),
            reported: Box::new(reported),
            fills_site_cap: None,
        }
    }

    #[test]
    fn a_report_names_its_problem_by_number_in_the_subject() {
        let written = write(&report_email("spam", "", ""));

        assert_eq!(written.subject, "Reporte del Problema 12");
    }

    #[test]
    fn a_report_about_a_solution_names_its_kind_and_its_address() {
        let solution = PostId::solution(Uuid::nil());
        let address = "https://problemas.example.test/soluciones/12-mapa-de-la-basura";

        let written = write(&report_email_about(
            Reported::Post(numbered_12(solution, address)),
            ("personal-data", "Sale mi nombre.", ""),
        ));

        assert_eq!(
            written.subject,
            "[Datos personales] Reporte de la Solución 12"
        );
        assert_eq!(
            written.body,
            "Alguien reportó la Solución 12 de Problem Repository.\n\
             \n\
             Motivo: Contiene datos personales míos o de otra persona\n\
             Recibido: 2026-12-12 17:03 UTC\n\
             Solución: https://problemas.example.test/soluciones/12-mapa-de-la-basura\n\
             Correo de quien reporta: no dejó correo, así que no se le puede responder.\n\
             \n\
             Lo que escribió:\n\
             Sale mi nombre.\n"
        );
    }

    /// The **Comment** numbered 57 under `post`.
    fn comment_under(post: ReportedPost) -> Reported {
        Reported::Comment(ReportedComment {
            id: Uuid::nil(),
            number: 57,
            address: format!("{}/comentarios/57", post.address),
            post,
        })
    }

    #[test]
    fn a_report_about_a_comment_names_it_its_address_its_post_and_the_command_that_hides_it() {
        let problem = numbered_12(PostId::problem(Uuid::nil()), ADDRESS);

        let written = write(&report_email_about(
            comment_under(problem),
            ("personal-data", "Sale mi nombre.", "ana@correo.com"),
        ));

        assert_eq!(
            written.subject,
            "[Datos personales] Reporte del comentario 57"
        );
        assert_eq!(written.reply_to.as_deref(), Some("ana@correo.com"));
        assert_eq!(
            written.body,
            "Alguien reportó el comentario 57, en el Problema 12, de Problem Repository.\n\
             \n\
             Motivo: Contiene datos personales míos o de otra persona\n\
             Recibido: 2026-12-12 17:03 UTC\n\
             Comentario: https://problemas.example.test/problemas/12-falta-alumbrado/comentarios/57\n\
             Problema: https://problemas.example.test/problemas/12-falta-alumbrado\n\
             Correo de quien reporta: ana@correo.com. Si respondes a este correo, tu respuesta \
             le llega a esa dirección.\n\
             Para ocultarlo: `backend comment hide --number 57 --reason personal-data`\n\
             \n\
             Lo que escribió:\n\
             Sale mi nombre.\n"
        );
    }

    #[test]
    fn a_report_about_a_comment_under_a_solution_names_the_solution() {
        let address = "https://problemas.example.test/soluciones/12-mapa-de-la-basura";
        let solution = numbered_12(PostId::solution(Uuid::nil()), address);

        let written = write(&report_email_about(
            comment_under(solution),
            ("spam", "", ""),
        ));

        assert_eq!(written.subject, "Reporte del comentario 57");
        for line in [
            "Alguien reportó el comentario 57, en la Solución 12, de Problem Repository.\n",
            "Solución: https://problemas.example.test/soluciones/12-mapa-de-la-basura\n",
            "Para ocultarlo: `backend comment hide --number 57 --reason spam`\n",
        ] {
            assert!(written.body.contains(line), "{}", written.body);
        }
    }

    #[test]
    fn a_report_of_personal_data_says_so_first_in_the_subject() {
        let written = write(&report_email("personal-data", "", ""));

        assert_eq!(
            written.subject,
            "[Datos personales] Reporte del Problema 12"
        );
    }

    #[test]
    fn a_report_with_a_reply_address_is_answered_there() {
        let written = write(&report_email("spam", "Es publicidad.", "Ana@Correo.com"));

        assert_eq!(written.reply_to.as_deref(), Some("ana@correo.com"));
        assert_eq!(
            written.body,
            "Alguien reportó el Problema 12 de Problem Repository.\n\
             \n\
             Motivo: Es spam o publicidad\n\
             Recibido: 2026-12-12 17:03 UTC\n\
             Problema: https://problemas.example.test/problemas/12-falta-alumbrado\n\
             Correo de quien reporta: ana@correo.com. Si respondes a este correo, tu respuesta \
             le llega a esa dirección.\n\
             \n\
             Lo que escribió:\n\
             Es publicidad.\n"
        );
    }

    #[test]
    fn a_report_without_a_reply_address_or_a_text_says_so() {
        let written = write(&report_email("other", "", ""));

        assert_eq!(written.reply_to, None);
        assert!(written.body.contains("Motivo: Otro\n"), "{}", written.body);
        assert!(
            written.body.contains(
                "Correo de quien reporta: no dejó correo, así que no se le puede responder.\n"
            ),
            "{}",
            written.body
        );
        assert!(
            written
                .body
                .ends_with("Lo que escribió:\n(no escribió nada)\n"),
            "{}",
            written.body
        );
    }

    #[test]
    fn each_reason_is_written_as_the_form_offers_it() {
        for (name, words) in [
            (
                "personal-data",
                "Contiene datos personales míos o de otra persona",
            ),
            ("spam", "Es spam o publicidad"),
            ("offensive-or-illegal", "Es ofensivo o ilegal"),
            ("other", "Otro"),
        ] {
            let written = write(&report_email(name, "", ""));

            assert!(
                written.body.contains(&format!("Motivo: {words}\n")),
                "{name}: {}",
                written.body
            );
        }
    }

    fn filling(cap: ReportCap) -> OperatorEmail {
        let OperatorEmail::Report {
            report, reported, ..
        } = report_email("spam", "", "")
        else {
            unreachable!("report_email writes a Report");
        };
        OperatorEmail::Report {
            report,
            reported,
            fills_site_cap: Some(cap),
        }
    }

    #[test]
    fn a_report_that_fills_the_sites_hourly_cap_warns_first_and_names_report_list() {
        let written = write(&filling(ReportCap::SITE_WIDE[0]));

        assert_eq!(written.subject, "Reporte del Problema 12");
        assert!(
            written.body.starts_with(
                "AVISO: con este reporte el sitio llegó a su límite de 30 reportes en una hora. \
                 Los reportes que lleguen después se guardan, pero no se envían por correo hasta \
                 que pase ese plazo. Para leerlos, usa `backend report list --since AAAA-MM-DD`.\n\
                 \n\
                 Alguien reportó el Problema 12 de Problem Repository.\n"
            ),
            "{}",
            written.body
        );
    }

    #[test]
    fn a_report_that_fills_the_sites_daily_cap_names_its_window_in_hours() {
        let written = write(&filling(ReportCap::SITE_WIDE[1]));

        assert!(
            written.body.starts_with(
                "AVISO: con este reporte el sitio llegó a su límite de 100 reportes en 24 horas."
            ),
            "{}",
            written.body
        );
    }

    #[test]
    fn a_report_that_fills_no_cap_carries_no_warning() {
        let written = write(&report_email("spam", "", ""));

        assert!(!written.body.contains("AVISO"), "{}", written.body);
    }

    #[test]
    fn the_problem_that_fills_the_sites_hourly_posting_cap_warns_that_posting_is_closed() {
        let [per_hour, _] = PostingCaps::POSTS.site_wide().unwrap();

        let written = write(&OperatorEmail::PostingCapFilled {
            kind: PostKind::Problem,
            number: 57,
            cap: per_hour,
        });

        assert_eq!(written.subject, "El sitio llegó a su límite de problemas");
        assert_eq!(
            written.body,
            "AVISO: con el Problema 57 el sitio llegó a su límite de 60 problemas en una hora. \
             Nadie puede publicar otro problema hasta que pase ese plazo; leer y reportar siguen \
             abiertos.\n\
             \n\
             Si es un abuso, puedes ocultar un problema con `backend problem hide` y bloquear a \
             un Miembro con `backend member block`.\n"
        );
        assert_eq!(written.reply_to, None);
    }

    #[test]
    fn the_upload_that_fills_the_sites_hourly_cap_warns_that_uploading_alone_is_closed() {
        let [per_hour, _] = IMAGE_UPLOAD_CAPS.site_wide().unwrap();

        let written = write(&OperatorEmail::UploadCapFilled { cap: per_hour });

        assert_eq!(written.subject, "El sitio llegó a su límite de fotos");
        assert_eq!(
            written.body,
            "AVISO: el sitio llegó a su límite de 100 fotos subidas en una hora, contando las \
             fotos de los problemas, las imágenes de las soluciones y las fotos de perfil. Nadie \
             puede subir otra hasta que pase ese plazo; publicar, leer y reportar siguen abiertos.\n\
             \n\
             Si es un abuso, puedes bloquear a un Miembro con `backend member block`.\n"
        );
        assert_eq!(written.reply_to, None);
    }

    #[test]
    fn the_upload_that_fills_the_sites_daily_cap_names_its_window_in_hours() {
        let [_, per_day] = IMAGE_UPLOAD_CAPS.site_wide().unwrap();

        let written = write(&OperatorEmail::UploadCapFilled { cap: per_day });

        assert!(
            written
                .body
                .starts_with("AVISO: el sitio llegó a su límite de 300 fotos subidas en 24 horas,"),
            "{}",
            written.body
        );
    }

    #[test]
    fn the_comment_that_fills_a_site_wide_cap_warns_that_commenting_alone_is_closed() {
        let [per_hour, per_day] = COMMENT_CAPS.site_wide().unwrap();

        for (cap, limit_and_window) in [
            (per_hour, "200 comentarios en una hora"),
            (per_day, "600 comentarios en 24 horas"),
        ] {
            let written = write(&OperatorEmail::CommentingCapFilled { number: 57, cap });

            assert_eq!(written.subject, "El sitio llegó a su límite de comentarios");
            assert_eq!(
                written.body,
                format!(
                    "AVISO: con el comentario 57 el sitio llegó a su límite de \
                     {limit_and_window}, contando las respuestas. Nadie puede escribir otro hasta \
                     que pase ese plazo; publicar, leer y reportar siguen abiertos.\n\
                     \n\
                     Si es un abuso, puedes ocultar un comentario con `backend comment hide` y \
                     bloquear a un Miembro con `backend member block`.\n"
                )
            );
            assert_eq!(written.reply_to, None);
        }
    }

    #[test]
    fn the_problem_that_fills_the_sites_daily_posting_cap_names_its_window_in_hours() {
        let [_, per_day] = PostingCaps::POSTS.site_wide().unwrap();

        let written = write(&OperatorEmail::PostingCapFilled {
            kind: PostKind::Problem,
            number: 200,
            cap: per_day,
        });

        assert!(
            written.body.starts_with(
                "AVISO: con el Problema 200 el sitio llegó a su límite de 200 problemas en 24 \
                 horas."
            ),
            "{}",
            written.body
        );
    }

    #[test]
    fn the_solution_that_fills_the_sites_hourly_posting_cap_warns_that_posting_solutions_is_closed()
    {
        let [per_hour, _] = PostingCaps::POSTS.site_wide().unwrap();

        let written = write(&OperatorEmail::PostingCapFilled {
            kind: PostKind::Solution,
            number: 57,
            cap: per_hour,
        });

        assert_eq!(written.subject, "El sitio llegó a su límite de soluciones");
        assert_eq!(
            written.body,
            "AVISO: con la Solución 57 el sitio llegó a su límite de 60 soluciones en una hora. \
             Nadie puede publicar otra solución hasta que pase ese plazo; publicar problemas, \
             leer y reportar siguen abiertos.\n\
             \n\
             Si es un abuso, puedes ocultar una solución con `backend solution hide` y bloquear \
             a un Miembro con `backend member block`.\n"
        );
        assert_eq!(written.reply_to, None);
    }

    #[test]
    fn the_test_email_says_what_it_proves_and_asks_for_no_answer() {
        let written = write(&OperatorEmail::Test);

        assert_eq!(written.subject, "Prueba del correo al Operador");
        assert_eq!(
            written.body,
            "Este es un correo de prueba de Problem Repository. Lo envió el comando `backend \
             operator email-test` para comprobar que los reportes y los avisos del sitio llegan \
             a este buzón. No hace falta responderlo."
        );
        assert_eq!(written.reply_to, None);
    }
}
