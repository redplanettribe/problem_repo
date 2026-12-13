//! The sample that fixes the threshold of similar **Problems** (spec #268, "Similar Problems"):
//! titles a community might post, typos and parts of words that must find their title, words
//! that must find nothing, and the misses the threshold accepts, searched through
//! `GET /api/v1/problems/search` against a freshly migrated Postgres in production's `C`
//! locale.
//!
//! Each typo has no exact match, so it reaches the fallback. A change to the threshold, to the
//! fold or to what the fallback compares shows here first.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::SIMILAR_PROBLEMS_THRESHOLD;
use axum::http::{Method, StatusCode};
use sqlx::PgPool;

use common::{TestResponse, send};

/// The titles, each with its **Place** when it has one.
const TITLES: [(&str, Option<&str>); 32] = [
    ("Semáforo dañado en la esquina", None),
    ("Alcantarilla tapada frente al mercado", None),
    ("Basura acumulada en el parque", None),
    ("Bache profundo en la avenida principal", None),
    ("Falta de iluminación en el puente peatonal", None),
    ("Ciclovía sin señalizar para bicicletas", None),
    ("Un niño perdido en la feria", None),
    ("Árboles caídos después de la tormenta", None),
    ("Fuga de agua potable en la vereda", None),
    ("Gatos callejeros sin vacunar", None),
    ("Contenedores de reciclaje llenos", None),
    ("Parada de bus sin techo", Some("La Floresta")),
    ("Ruido nocturno de discotecas", None),
    ("Escuela sin acceso para sillas de ruedas", None),
    ("Grafitis en la fachada de la biblioteca", None),
    ("Inundación en el paso a desnivel", None),
    ("Cables eléctricos colgando sobre la calle", None),
    ("Plaga de ratas en el mercado municipal", None),
    ("Vidrio roto en la cancha de fútbol", None),
    ("Hospital sin medicinas para diabéticos", None),
    ("Transporte escolar insuficiente", Some("Cumbayá")),
    ("Robo de medidores de agua", None),
    ("Humo de quema de basura", None),
    ("Parque infantil con juegos oxidados", None),
    ("Teléfono público abandonado", None),
    ("Mascotas abandonadas en el refugio", None),
    ("Huecos en la acera del colegio", Some("Guápulo")),
    ("Contaminación del río Machángara", None),
    ("Falta de rampas en el centro de salud", None),
    ("Calle de tierra sin pavimentar", Some("Chillogallo")),
    ("Aceras invadidas por vendedores", None),
    ("Señal de celular débil en el barrio", None),
];

/// Typos and parts of words, each with the title it must find.
const FOUND: [(&str, &str); 38] = [
    ("semafaro", "Semáforo dañado en la esquina"),
    ("semaf", "Semáforo dañado en la esquina"),
    ("alcantarila", "Alcantarilla tapada frente al mercado"),
    ("alcantariya", "Alcantarilla tapada frente al mercado"),
    ("alcant", "Alcantarilla tapada frente al mercado"),
    ("basurra", "Basura acumulada en el parque"),
    ("avenda", "Bache profundo en la avenida principal"),
    ("pricipal", "Bache profundo en la avenida principal"),
    ("iluminasion", "Falta de iluminación en el puente peatonal"),
    ("bibliot", "Grafitis en la fachada de la biblioteca"),
    ("peatonla", "Falta de iluminación en el puente peatonal"),
    ("tormeta", "Árboles caídos después de la tormenta"),
    ("vacunnar", "Gatos callejeros sin vacunar"),
    ("bacunar", "Gatos callejeros sin vacunar"),
    ("recicl", "Contenedores de reciclaje llenos"),
    ("floreta", "Parada de bus sin techo"),
    ("biblioteka", "Grafitis en la fachada de la biblioteca"),
    ("bivlioteca", "Grafitis en la fachada de la biblioteca"),
    ("fachda", "Grafitis en la fachada de la biblioteca"),
    ("graffiti", "Grafitis en la fachada de la biblioteca"),
    ("inundasion", "Inundación en el paso a desnivel"),
    ("desnibel", "Inundación en el paso a desnivel"),
    ("electicos", "Cables eléctricos colgando sobre la calle"),
    ("rattas", "Plaga de ratas en el mercado municipal"),
    ("medisinas", "Hospital sin medicinas para diabéticos"),
    // 0.54: lost at the spec's starting value of 0.55.
    ("medizinas", "Hospital sin medicinas para diabéticos"),
    ("trasporte", "Transporte escolar insuficiente"),
    ("medidres", "Robo de medidores de agua"),
    ("osidados", "Parque infantil con juegos oxidados"),
    ("telefno", "Teléfono público abandonado"),
    ("guapulu", "Huecos en la acera del colegio"),
    ("colegyo", "Huecos en la acera del colegio"),
    ("contaminasion", "Contaminación del río Machángara"),
    ("machangra", "Contaminación del río Machángara"),
    ("pabimentar", "Calle de tierra sin pavimentar"),
    // 0.545: lost at the spec's starting value of 0.55.
    ("pavimetnar", "Calle de tierra sin pavimentar"),
    ("bendedores", "Aceras invadidas por vendedores"),
    ("selular", "Señal de celular débil en el barrio"),
];

/// Words that must find nothing: unrelated to every title, some of them as close to one as a
/// typo is (`perro` to "perdido", `playa` to "Plaga", `televisor` to "Teléfono").
const NOTHING: [&str; 30] = [
    "xilofono",
    "perro",
    "playa",
    "televisor",
    "astronauta",
    "pizza",
    "chocolate",
    "volcan",
    "guitarra",
    "ajedrez",
    "pinguino",
    "mariposa",
    "ballena",
    "elefante",
    "universidad",
    "computadora",
    "montaña",
    "cerveza",
    "comunicacion",
    "administracion",
    "investigacion",
    "alimentacion",
    "estacionamiento",
    "constitucion",
    "internet",
    "impuestos",
    "presupuesto",
    "policia",
    "libro",
    "carro",
];

/// Typos the threshold does not catch, each with the title it misses. They are tests too, so a
/// change that fixes or worsens one is seen. Most score exactly half, as `perro` does against
/// "perdido"; a swapped pair of letters or a changed first letter breaks most of a short
/// word's trigrams.
const MISSED: [(&str, &str); 12] = [
    ("bisicleta", "Ciclovía sin señalizar para bicicletas"),
    ("arvoles", "Árboles caídos después de la tormenta"),
    ("ranpas", "Falta de rampas en el centro de salud"),
    ("cunbaya", "Transporte escolar insuficiente"),
    ("fubtol", "Vidrio roto en la cancha de fútbol"),
    ("trasnporte", "Transporte escolar insuficiente"),
    ("ilimunacion", "Falta de iluminación en el puente peatonal"),
    ("mazcotas", "Mascotas abandonadas en el refugio"),
    ("refujio", "Mascotas abandonadas en el refugio"),
    ("escuala", "Escuela sin acceso para sillas de ruedas"),
    ("dicoteca", "Ruido nocturno de discotecas"),
    ("cayejeros", "Gatos callejeros sin vacunar"),
];

async fn store_the_titles(pool: &PgPool) {
    for (title, place) in TITLES {
        sqlx::query("INSERT INTO problems (title, place, description) VALUES ($1, $2, '')")
            .bind(title)
            .bind(place)
            .execute(pool)
            .await
            .unwrap();
    }
}

/// Searches `word` logged out, every byte but an ASCII letter escaped in the query string.
async fn search(pool: &PgPool, word: &str) -> TestResponse {
    let encoded: String = word
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphabetic() {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    let uri = format!("/api/v1/problems/search?q={encoded}");
    let response = send(pool, Method::GET, &uri, None).await;
    assert_eq!(response.status, StatusCode::OK, "{word}: {}", response.body);
    response
}

fn titles(response: &TestResponse) -> Vec<&str> {
    response.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect()
}

#[test]
fn the_threshold_lies_between_the_bounds_the_spec_allows() {
    assert!(
        (0.45..=0.6).contains(&SIMILAR_PROBLEMS_THRESHOLD),
        "{SIMILAR_PROBLEMS_THRESHOLD}"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_typo_finds_its_title_among_similar_problems(pool: PgPool) {
    store_the_titles(&pool).await;

    let mut wrong = Vec::new();
    for (word, title) in FOUND {
        let response = search(&pool, word).await;
        if response.body["similar"] != true || !titles(&response).contains(&title) {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn every_word_that_must_find_nothing_finds_nothing(pool: PgPool) {
    store_the_titles(&pool).await;

    let mut wrong = Vec::new();
    for word in NOTHING {
        let response = search(&pool, word).await;
        if response.body["total"] != 0 || response.body["similar"] != false {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_accepted_misses_do_not_find_their_title(pool: PgPool) {
    store_the_titles(&pool).await;

    let mut wrong = Vec::new();
    for (word, title) in MISSED {
        let response = search(&pool, word).await;
        if titles(&response).contains(&title) {
            wrong.push(format!("{word} -> {}", response.body));
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}
