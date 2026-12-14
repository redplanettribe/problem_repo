-- Sample Problems, Members and Votes for local development only; production gets no seed data
-- (ADR 0007). Applied by `just dev`, `just db-reset` and `just seed`. Idempotent: every row has a
-- fixed key, fixed timestamps and, for a Problem, a fixed number, so running it again leaves the
-- same rows. It never updates a row, so a database seeded by an older version of this file
-- keeps the old rows; `just db-reset` loads these.
--
-- The sample Images and vecina's Avatar are not here: `just seed` puts them after this file with
-- the `seed-pictures` binary (crates/api/src/images/seed.rs), which cleans the files of
-- pictures/ as an upload is and writes their objects to the image store before their rows.

-- One Member to log in as on the local stack: ask for a Login code for vecina@example.test at
-- /entrar and read it in the backend's logs (`LOGIN_CODE_SENDER=log`). She consented to the
-- Privacy notice version in force, `CONSENT_VERSION` in the `api` crate; a test holds the two
-- together.
-- `tendera` and `ciclista` are there to cast Votes beside hers, and log in the same way; their
-- Public pages show another Member's list (tendera's) and the empty state (ciclista's).
INSERT INTO members (id, username, username_folded, consented_at, consent_version)
VALUES
    ('019af5a0-6c00-7000-8000-0000000000a1', 'vecina', 'vecina', '2026-12-01 09:00:00-05', 2),
    ('019af5a0-6c00-7000-8000-0000000000a2', 'tendera', 'tendera', '2026-12-02 10:00:00-05', 2),
    ('019af5a0-6c00-7000-8000-0000000000a3', 'ciclista', 'ciclista', '2026-12-03 11:00:00-05', 2)
ON CONFLICT (id) DO NOTHING;

INSERT INTO logins (issuer, subject, member_id)
VALUES
    ('email', 'vecina@example.test', '019af5a0-6c00-7000-8000-0000000000a1'),
    ('email', 'tendera@example.test', '019af5a0-6c00-7000-8000-0000000000a2'),
    ('email', 'ciclista@example.test', '019af5a0-6c00-7000-8000-0000000000a3')
ON CONFLICT (issuer, subject) DO NOTHING;

-- The sample Problems keep the same numbers on every machine, 1 upward in order of creation, so
-- a local address works for everyone (ADR 0018). vecina posted 1 to 5 and tendera posted 6;
-- ciclista posted none. Four of these six have a Place and two do not; 7 to 26 follow below.
--
-- Every state of vecina's Public page shows locally (spec #249): 2 was edited after it was
-- posted, so its page says "Editado el", and 3 is Hidden, so logged in as her, her page marks it
-- "Oculto" and its notice has its second line; nobody else sees 3. 3 is the one with no Vote,
-- so no count the checks read changes, and the site check (`just e2e`) hides a Problem of its
-- own run, never this one. A
-- saved edit sets `edited_at` and `updated_at` to the same instant, as here.
INSERT INTO problems (
    id, number, title, description, place, posted_by, created_at, updated_at, edited_at,
    hidden_at, hidden_reason
)
VALUES
    (
        '019af5a0-6c00-7000-8000-000000000001',
        1,
        'Horarios de buses en tiempo real',
        'Quienes usan el transporte público en Quito no saben cuándo llega el próximo bus y pierden tiempo esperando en la parada.',
        'Quito',
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-02 08:30:00-05',
        '2026-11-02 08:30:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000002',
        2,
        'Turnos en centros de salud del barrio',
        'Para conseguir un turno en el centro de salud hay que hacer fila desde la madrugada, sin saber si quedarán cupos.',
        'Chillogallo, Quito',
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-10 14:15:00-05',
        '2026-11-12 18:05:00-05',
        '2026-11-12 18:05:00-05',
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000003',
        3,
        'Inventario compartido de la feria',
        'Las vendedoras de la feria llevan sus ventas en cuadernos y no pueden saber qué productos se acaban cada semana.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-21 10:00:00-05',
        '2026-11-21 10:00:00-05',
        NULL,
        '2026-11-22 09:30:00-05', 'other'
    ),
    (
        '019af5a0-6c00-7000-8000-000000000004',
        4,
        'Reportar baches y luminarias dañadas',
        'Los vecinos ven baches y luminarias dañadas, pero no tienen una forma sencilla de reportarlos y seguir su arreglo.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-12-01 19:45:00-05',
        '2026-12-01 19:45:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000005',
        5,
        'Cuidado de niños entre vecinos',
        'Madres y padres que trabajan por turnos no encuentran quién cuide a sus hijos unas horas, aunque haya vecinos dispuestos a ayudar.',
        'Cuenca',
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-12-05 11:20:00-05',
        '2026-12-05 11:20:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000006',
        6,
        'Agua potable cortada sin aviso',
        'En el barrio cortan el agua sin avisar y las familias no alcanzan a llenar tanques antes del corte.',
        'Guayaquil',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 07:40:00-05',
        '2026-12-10 07:40:00-05',
        NULL,
        NULL, NULL
    )
ON CONFLICT (id) DO NOTHING;

-- Every state of search shows locally (spec #268, "The dev seed"), and the site check (`just
-- e2e`) searches for these words, so each is named here and held where it is said to be:
-- - `árboles`: 7's title opens with an accented capital, "Árboles"; `arboles` finds it.
-- - `baños`: 8's title holds an ñ; `banos` finds it.
-- - `parque` and `parques`: the singular is 9's title and the plural 10's, and either word
--   finds both; no other Problem holds either.
-- - `cuenca`: only in a Place, 5's; no title or description holds it.
-- - `madrugada`: only in a description, 2's; no title or Place holds it.
-- - `inventario`: only in the Hidden 3, so a search for it finds nothing, its poster vecina's
--   included, and no shown title or Place is similar to it.
-- - `barrio`: shared by 22 Problems that are not Hidden, 2, 6 and every one of 7 to 26, more
--   than the 20 of a page, so a search for it shows the page links and a second page of 2.
-- tendera posted 7 to 26, so her Public page has a second page too, and vecina's stays as it
-- was. They are newer than 1 to 6, hold no Vote, and none is edited or Hidden.
-- A local database can already hold Problems numbered 7 upward, posted on the local stack, so
-- this insert skips a row whose number is taken as well as one already seeded, instead of
-- failing; `just db-reset` loads them all.
INSERT INTO problems (
    id, number, title, description, place, posted_by, created_at, updated_at, edited_at,
    hidden_at, hidden_reason
)
VALUES
    (
        '019af5a0-6c00-7000-8000-000000000007',
        7,
        'Árboles caídos que nadie retira',
        'Después de cada tormenta quedan árboles caídos sobre las veredas del barrio y pasan semanas hasta que alguien los retira.',
        'Loja',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 09:00:00-05',
        '2026-12-10 09:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000008',
        8,
        'Baños públicos cerrados en el mercado',
        'El único mercado del barrio tiene los baños cerrados casi todo el día y la gente no tiene adónde ir.',
        'Ambato',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 11:00:00-05',
        '2026-12-10 11:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000009',
        9,
        'Parque sin bancas ni sombra',
        'El parque del barrio no tiene bancas ni techo, y las personas mayores no pueden quedarse ni un rato.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 13:00:00-05',
        '2026-12-10 13:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000010',
        10,
        'Parques cerrados los fines de semana',
        'Los parques cercanos al barrio cierran sus puertas los sábados y domingos, justo cuando las familias pueden ir.',
        'Ibarra',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 15:00:00-05',
        '2026-12-10 15:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000011',
        11,
        'Recolección de basura irregular',
        'El camión de la basura pasa por el barrio un día sí y tres no, y las fundas se acumulan en las esquinas.',
        'Manta',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 17:00:00-05',
        '2026-12-10 17:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000012',
        12,
        'Perros callejeros sin atención',
        'Hay perros callejeros heridos en el barrio y nadie sabe a quién llamar para que los atiendan.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 19:00:00-05',
        '2026-12-10 19:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000013',
        13,
        'Semáforo apagado en la avenida principal',
        'El semáforo de la entrada al barrio lleva un mes apagado y cruzar la avenida se volvió peligroso.',
        'Machala',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 21:00:00-05',
        '2026-12-10 21:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000014',
        14,
        'Clases de refuerzo escolar gratuitas',
        'Niñas y niños del barrio se atrasan en matemáticas y sus familias no pueden pagar clases particulares.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-10 23:00:00-05',
        '2026-12-10 23:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000015',
        15,
        'Fugas de agua en la calle',
        'Una tubería rota deja correr agua por una calle del barrio desde hace días y nadie responde los reclamos.',
        'Riobamba',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 01:00:00-05',
        '2026-12-11 01:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000016',
        16,
        'Música alta hasta muy tarde',
        'Las fiestas en las casas del barrio siguen con música alta hasta muy tarde y los vecinos no logran dormir.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 03:00:00-05',
        '2026-12-11 03:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000017',
        17,
        'Calles sin nombre ni numeración',
        'Las calles del barrio no tienen nombre ni número, y los repartidores y las ambulancias no encuentran las casas.',
        'Portoviejo',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 05:00:00-05',
        '2026-12-11 05:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000018',
        18,
        'Transporte escolar inseguro',
        'Los buses que llevan a los estudiantes del barrio a la escuela van llenos y sin cinturones de seguridad.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 07:00:00-05',
        '2026-12-11 07:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000019',
        19,
        'Huertos comunitarios sin agua para regar',
        'Los vecinos quieren sembrar en un terreno baldío del barrio, pero no tienen agua ni herramientas.',
        'Latacunga',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 09:00:00-05',
        '2026-12-11 09:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000020',
        20,
        'Adultos mayores que viven solos',
        'Varias personas mayores del barrio viven solas y nadie sabe si comieron o si necesitan un médico.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 11:00:00-05',
        '2026-12-11 11:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000021',
        21,
        'Internet lento en la escuela pública',
        'La escuela del barrio tiene una conexión tan lenta que los estudiantes no pueden hacer sus tareas en línea.',
        'Esmeraldas',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 13:00:00-05',
        '2026-12-11 13:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000022',
        22,
        'Veredas rotas que impiden pasar sillas de ruedas',
        'Las veredas del barrio están rotas y quienes usan silla de ruedas tienen que bajar a la calzada.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 15:00:00-05',
        '2026-12-11 15:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000023',
        23,
        'Mascotas perdidas sin forma de avisar',
        'Cuando se pierde una mascota en el barrio, los avisos pegados en los postes se borran con la lluvia.',
        'Tulcán',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 17:00:00-05',
        '2026-12-11 17:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000024',
        24,
        'Reciclaje sin punto de acopio',
        'Hay vecinos del barrio que separan el plástico y el cartón, pero no tienen dónde dejarlo.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 19:00:00-05',
        '2026-12-11 19:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000025',
        25,
        'Inundaciones cada vez que llueve',
        'Las alcantarillas del barrio se tapan y con cada aguacero el agua entra a las casas.',
        'Babahoyo',
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 21:00:00-05',
        '2026-12-11 21:00:00-05',
        NULL,
        NULL, NULL
    ),
    (
        '019af5a0-6c00-7000-8000-000000000026',
        26,
        'Canchas deportivas sin iluminación',
        'La cancha del barrio queda a oscuras desde las seis de la tarde y los jóvenes ya no pueden jugar.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a2',
        '2026-12-11 23:00:00-05',
        '2026-12-11 23:00:00-05',
        NULL,
        NULL, NULL
    )
ON CONFLICT DO NOTHING;

-- Naming the numbers leaves the sequence behind them: move it past the highest, never back.
SELECT setval(
    'problems_number_seq',
    greatest((SELECT max(number) FROM problems), (SELECT last_value FROM problems_number_seq))
);

-- Votes that give the sample Problems different counts, so both orders of the list show
-- something locally: 1 has 3, 2 and 4 tie at 2 (4, the newer, comes first), 5 has 1, and 6,
-- the Hidden 3 and 7 to 26 have none. vecina voted for 1 and 4 and not for the others, so
-- logged in as her the list shows Problems she voted for and Problems she did not.
INSERT INTO votes (problem_id, member_id, cast_at)
VALUES
    ('019af5a0-6c00-7000-8000-000000000001', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-06 08:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000001', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-06 09:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000001', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-06 10:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000002', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-07 08:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000002', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-07 09:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000004', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-08 08:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000004', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-08 09:00:00-05'),
    ('019af5a0-6c00-7000-8000-000000000005', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-09 08:00:00-05')
ON CONFLICT (problem_id, member_id) DO NOTHING;
