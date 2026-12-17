//! The invented **Repositories** that answer in place of the real hosts' (spec #333, "Locally").
//! Their addresses are on the real hosts, whose owner `minka-ec` nobody had taken when they were
//! written, and nothing here asks a host for them.
//!
//! CONTRIBUTING.md lists them for whoever tries the form; change both together. The dev seed
//! (backend/seeds/dev.sql) posts some of them as **Solutions**, with the same host, id, path and
//! licence, which tests/seed_solutions.rs holds.

use domain::solutions::application::{HostAnswer, PublicRepository};
use domain::solutions::{RepositoryAddress, RepositoryHost};

/// An invented public **Repository**.
struct SampleRepository {
    host: RepositoryHost,
    host_repository_id: i64,
    path: &'static str,
    /// The path it had before it was renamed, which still answers for it.
    old_path: Option<&'static str>,
    licence: Option<&'static str>,
}

/// Codeberg's have no licence because Codeberg reports none.
const PUBLIC: [SampleRepository; 27] = [
    // No Solution of the dev seed, so each can be posted locally.
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_001,
        path: "minka-ec/mapa-basura",
        old_path: None,
        licence: Some("AGPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_002,
        path: "minka-ec/farmacias-de-turno",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_003,
        path: "minka-ec/alertas-de-lluvia",
        old_path: Some("minka-ec/lluvia-quito"),
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitLab,
        host_repository_id: 90_000_001,
        path: "minka-ec/salud/turnos-medicos",
        old_path: None,
        licence: Some("Apache-2.0"),
    },
    SampleRepository {
        host: RepositoryHost::Codeberg,
        host_repository_id: 9_000_001,
        path: "minka-ec/cortes-de-agua",
        old_path: None,
        licence: None,
    },
    // The dev seed's Solutions.
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_101,
        path: "minka-ec/cuaderno-de-feria",
        old_path: None,
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_102,
        path: "minka-ec/buses-en-vivo",
        old_path: None,
        licence: Some("AGPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitLab,
        host_repository_id: 90_000_101,
        path: "minka-ec/movilidad/paradas",
        old_path: None,
        licence: Some("GPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::Codeberg,
        host_repository_id: 9_000_101,
        path: "minka-ec/rutas-a-pie",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_103,
        path: "minka-ec/fila-virtual",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_104,
        path: "minka-ec/baches-a-la-vista",
        old_path: None,
        licence: Some("Apache-2.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_105,
        path: "minka-ec/tablon-de-avisos",
        old_path: None,
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_106,
        path: "minka-ec/yachay",
        old_path: None,
        licence: Some("GPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::Codeberg,
        host_repository_id: 9_000_102,
        path: "minka-ec/goteras",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitLab,
        host_repository_id: 90_000_102,
        path: "minka-ec/clima/lluvia-segura",
        old_path: None,
        licence: Some("AGPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_107,
        path: "minka-ec/nombres-de-calles",
        old_path: None,
        licence: Some("Apache-2.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_108,
        path: "minka-ec/hora-de-dormir",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitLab,
        host_repository_id: 90_000_103,
        path: "minka-ec/huertos/riego-por-turnos",
        old_path: None,
        licence: Some("GPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::Codeberg,
        host_repository_id: 9_000_103,
        path: "minka-ec/camino-sin-gradas",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_109,
        path: "minka-ec/cancha-libre",
        old_path: None,
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_110,
        path: "minka-ec/dia-de-recoleccion",
        old_path: None,
        licence: Some("AGPL-3.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_111,
        path: "minka-ec/acopio",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::Codeberg,
        host_repository_id: 9_000_104,
        path: "minka-ec/sombra-para-todos",
        old_path: None,
        licence: None,
    },
    SampleRepository {
        host: RepositoryHost::GitLab,
        host_repository_id: 90_000_104,
        path: "minka-ec/espacios/puertas-abiertas",
        old_path: None,
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_112,
        path: "minka-ec/llaves-del-mercado",
        old_path: None,
        licence: Some("Apache-2.0"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_113,
        path: "minka-ec/ramas-caidas",
        old_path: None,
        licence: Some("MIT"),
    },
    SampleRepository {
        host: RepositoryHost::GitHub,
        host_repository_id: 900_000_114,
        path: "minka-ec/cruce-seguro",
        old_path: None,
        licence: None,
    },
];

/// The path that is never answered, on any of the hosts.
const NEVER_ANSWERED: &str = "minka-ec/sin-respuesta";

/// The path that is answered as if its host's limit were spent, on any of the hosts.
const LIMIT_SPENT: &str = "minka-ec/limite-agotado";

/// What the host of `address` answers about it. An address that is none of the samples' has no
/// public **Repository**, `github.com/minka-ec/no-existe` among them.
///
/// Paths are compared without regard to capitals, as the hosts compare them.
pub fn answer(address: &RepositoryAddress) -> HostAnswer {
    let asked = |path: &str| path.eq_ignore_ascii_case(address.path());
    if asked(NEVER_ANSWERED) {
        return HostAnswer::CouldNotAnswer;
    }
    if asked(LIMIT_SPENT) {
        return HostAnswer::NotAsked;
    }
    PUBLIC
        .iter()
        .filter(|sample| sample.host == address.host())
        .find(|sample| asked(sample.path) || sample.old_path.is_some_and(asked))
        .map_or(HostAnswer::NoPublicRepository, |sample| {
            HostAnswer::Public(PublicRepository {
                host: sample.host,
                host_repository_id: sample.host_repository_id,
                path: sample.path.to_owned(),
                licence: sample.licence.map(str::to_owned),
            })
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn ask(typed: &str) -> HostAnswer {
        answer(&RepositoryAddress::new(typed).unwrap())
    }

    fn public(
        host: RepositoryHost,
        host_repository_id: i64,
        path: &str,
        licence: Option<&str>,
    ) -> HostAnswer {
        HostAnswer::Public(PublicRepository {
            host,
            host_repository_id,
            path: path.to_owned(),
            licence: licence.map(str::to_owned),
        })
    }

    #[test]
    fn a_repository_on_each_host_is_public_with_or_without_a_licence() {
        for (typed, answered) in [
            (
                "https://github.com/minka-ec/mapa-basura",
                public(
                    RepositoryHost::GitHub,
                    900_000_001,
                    "minka-ec/mapa-basura",
                    Some("AGPL-3.0"),
                ),
            ),
            (
                "https://github.com/minka-ec/farmacias-de-turno",
                public(
                    RepositoryHost::GitHub,
                    900_000_002,
                    "minka-ec/farmacias-de-turno",
                    None,
                ),
            ),
            (
                "https://gitlab.com/minka-ec/salud/turnos-medicos",
                public(
                    RepositoryHost::GitLab,
                    90_000_001,
                    "minka-ec/salud/turnos-medicos",
                    Some("Apache-2.0"),
                ),
            ),
            (
                "https://codeberg.org/minka-ec/cortes-de-agua",
                public(
                    RepositoryHost::Codeberg,
                    9_000_001,
                    "minka-ec/cortes-de-agua",
                    None,
                ),
            ),
        ] {
            assert_eq!(ask(typed), answered, "{typed}");
        }
    }

    #[test]
    fn the_renamed_one_answers_under_either_name_with_one_id_and_its_current_path() {
        let renamed = public(
            RepositoryHost::GitHub,
            900_000_003,
            "minka-ec/alertas-de-lluvia",
            Some("MIT"),
        );

        assert_eq!(ask("github.com/minka-ec/lluvia-quito"), renamed);
        assert_eq!(ask("github.com/minka-ec/alertas-de-lluvia"), renamed);
    }

    #[test]
    fn a_path_in_other_capitals_answers_with_the_canonical_one() {
        assert_eq!(
            ask("github.com/Minka-EC/Mapa-Basura"),
            ask("github.com/minka-ec/mapa-basura")
        );
    }

    #[test]
    fn an_address_that_is_no_samples_has_no_public_repository() {
        for typed in [
            "github.com/minka-ec/no-existe",
            // A sample's path, on another host.
            "codeberg.org/minka-ec/mapa-basura",
        ] {
            assert_eq!(ask(typed), HostAnswer::NoPublicRepository, "{typed}");
        }
    }

    #[test]
    fn one_path_is_never_answered_and_one_never_asked_for_whichever_the_host() {
        for host in ["github.com", "gitlab.com", "codeberg.org"] {
            for (path, answered) in [
                ("minka-ec/sin-respuesta", HostAnswer::CouldNotAnswer),
                ("minka-ec/limite-agotado", HostAnswer::NotAsked),
            ] {
                assert_eq!(ask(&format!("{host}/{path}")), answered, "{host}/{path}");
            }
        }
    }
}
