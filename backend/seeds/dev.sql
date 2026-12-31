-- Sample Problems, Solutions, Members, Votes, Categories, Tags and Comments for local development
-- only; production gets no seed data (ADR 0007). Applied by `just dev`, `just db-reset` and
-- `just seed`.
-- Idempotent: every row has a fixed key, fixed timestamps and, for a Problem or a Solution, a
-- fixed number, so running it again leaves the same rows. Besides the searched words of the sample
-- Problems and Solutions, which it rebuilds from their Categories and Tags, it never updates a row,
-- so a database seeded by an older version of this file keeps the old rows; `just db-reset` loads
-- these.
--
-- The sample Images, of Problems and of a Solution, and vecina's Avatar are not here: `just
-- seed` puts them after this file with the `seed-pictures` binary (crates/api/src/images/seed.rs),
-- which cleans the files of pictures/ as an upload is and writes their objects to the image store
-- before their rows.

-- One Member to log in as on the local stack: ask for a Login code for vecina@example.test at
-- /entrar and read it in the backend's logs (`LOGIN_CODE_SENDER=log`). She consented to the
-- Privacy notice version in force, `CONSENT_VERSION` in the `api` crate; a test holds the two
-- together.
-- `tendera` and `ciclista` are there to cast Votes and write Comments beside hers, and log in the
-- same way; their Public pages show another Member's list (tendera's) and the empty state
-- (ciclista's).
INSERT INTO members (id, username, username_folded, consented_at, consent_version)
VALUES
    ('019af5a0-6c00-7000-8000-0000000000a1', 'vecina', 'vecina', '2026-12-01 09:00:00-05', 3),
    ('019af5a0-6c00-7000-8000-0000000000a2', 'tendera', 'tendera', '2026-12-02 10:00:00-05', 3),
    ('019af5a0-6c00-7000-8000-0000000000a3', 'ciclista', 'ciclista', '2026-12-03 11:00:00-05', 3)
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
-- was. They are newer than 1 to 6, hold no Vote, and none is edited or Hidden. 26 was posted
-- together with the Solution 15, below, so it is a day newer than 25.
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
        '2026-12-12 23:00:00-05',
        '2026-12-12 23:00:00-05',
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

-- Every state of Categories and Tags shows locally (spec #311, "Locally"). Most sample
-- Problems are filed under one or two Categories; 4 under three; 12 under "Otro" alone; 16
-- under none, as a Problem from before Categories is, so its edit form asks for one.
-- Only a sample Problem this file added and that is filed under nothing yet, so a Problem
-- posted locally under a seeded number, and a sample one filed again locally, are left as they
-- are, and running this again changes nothing.
INSERT INTO problem_categories (problem_id, category_slug)
SELECT problems.id, filed.category_slug
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-000000000001'::uuid, 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000002', 'salud'),
        ('019af5a0-6c00-7000-8000-000000000002', 'tramites'),
        ('019af5a0-6c00-7000-8000-000000000003', 'economia'),
        ('019af5a0-6c00-7000-8000-000000000004', 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000004', 'seguridad'),
        ('019af5a0-6c00-7000-8000-000000000004', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000005', 'comunidad'),
        ('019af5a0-6c00-7000-8000-000000000006', 'servicios-basicos'),
        ('019af5a0-6c00-7000-8000-000000000007', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000007', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-000000000008', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000008', 'salud'),
        ('019af5a0-6c00-7000-8000-000000000009', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000010', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000010', 'comunidad'),
        ('019af5a0-6c00-7000-8000-000000000011', 'basura'),
        ('019af5a0-6c00-7000-8000-000000000012', 'otro'),
        ('019af5a0-6c00-7000-8000-000000000013', 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000013', 'seguridad'),
        ('019af5a0-6c00-7000-8000-000000000014', 'educacion'),
        ('019af5a0-6c00-7000-8000-000000000015', 'servicios-basicos'),
        ('019af5a0-6c00-7000-8000-000000000017', 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000017', 'tramites'),
        ('019af5a0-6c00-7000-8000-000000000018', 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000018', 'educacion'),
        ('019af5a0-6c00-7000-8000-000000000019', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-000000000019', 'comunidad'),
        ('019af5a0-6c00-7000-8000-000000000020', 'salud'),
        ('019af5a0-6c00-7000-8000-000000000020', 'comunidad'),
        ('019af5a0-6c00-7000-8000-000000000021', 'servicios-basicos'),
        ('019af5a0-6c00-7000-8000-000000000021', 'educacion'),
        ('019af5a0-6c00-7000-8000-000000000022', 'movilidad'),
        ('019af5a0-6c00-7000-8000-000000000022', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-000000000023', 'comunidad'),
        ('019af5a0-6c00-7000-8000-000000000024', 'basura'),
        ('019af5a0-6c00-7000-8000-000000000024', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-000000000025', 'servicios-basicos'),
        ('019af5a0-6c00-7000-8000-000000000025', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-000000000026', 'seguridad'),
        ('019af5a0-6c00-7000-8000-000000000026', 'espacio-publico')
) AS filed (problem_id, category_slug)
JOIN problems ON problems.id = filed.problem_id
WHERE NOT EXISTS (SELECT FROM problem_categories WHERE problem_id = problems.id)
ON CONFLICT DO NOTHING;

-- A handful of Tags, each as the `domain` crate cleans and folds what a Member types: SQL never
-- folds a Tag, so `folded` is written out here, and a test holds each pair to `Tag::new`.
-- "sin respuesta" is carried by six Problems and "niñez" by four, so the popular Tags have an
-- order; 4 carries six, the most a Problem may; "mercados populares" is carried by the Hidden 3
-- alone, so its list is a 404 and the hints leave it out; many carry none. The last four are
-- carried by Solutions alone, below. A Tag a maintainer refused or merged away locally is not
-- created again.
INSERT INTO tags (id, folded, display)
SELECT seeded.id::uuid, seeded.folded, seeded.display
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-0000000000d1', 'sin respuesta', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-0000000000d2', 'ninez', 'niñez'),
        ('019af5a0-6c00-7000-8000-0000000000d3', 'buses', 'buses'),
        ('019af5a0-6c00-7000-8000-0000000000d4', 'turnos', 'turnos'),
        ('019af5a0-6c00-7000-8000-0000000000d5', 'mercados populares', 'mercados populares'),
        ('019af5a0-6c00-7000-8000-0000000000d6', 'baches', 'baches'),
        ('019af5a0-6c00-7000-8000-0000000000d7', 'alumbrado publico', 'alumbrado público'),
        ('019af5a0-6c00-7000-8000-0000000000d8', 'seguridad vial', 'seguridad vial'),
        ('019af5a0-6c00-7000-8000-0000000000d9', 'reportes', 'reportes'),
        ('019af5a0-6c00-7000-8000-0000000000da', 'noche', 'noche'),
        ('019af5a0-6c00-7000-8000-0000000000db', 'animales', 'animales'),
        ('019af5a0-6c00-7000-8000-0000000000dc', 'accesibilidad', 'accesibilidad'),
        ('019af5a0-6c00-7000-8000-0000000000dd', 'mapas', 'mapas'),
        ('019af5a0-6c00-7000-8000-0000000000de', 'sin conexion', 'sin conexión'),
        ('019af5a0-6c00-7000-8000-0000000000df', 'datos abiertos', 'datos abiertos'),
        ('019af5a0-6c00-7000-8000-0000000000e0', 'fotos', 'fotos')
) AS seeded (id, folded, display)
WHERE NOT EXISTS (SELECT FROM refused_tags WHERE refused_tags.folded = seeded.folded)
  AND NOT EXISTS (SELECT FROM merged_tags WHERE merged_tags.folded = seeded.folded)
ON CONFLICT DO NOTHING;

-- Joined by folded form, so a Tag a Member already created locally under another key is the
-- one carried. Only a sample Problem that carries no Tag yet, as above.
INSERT INTO problem_tags (problem_id, tag_id)
SELECT problems.id, tags.id
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-000000000001'::uuid, 'buses'),
        ('019af5a0-6c00-7000-8000-000000000002', 'turnos'),
        ('019af5a0-6c00-7000-8000-000000000003', 'mercados populares'),
        ('019af5a0-6c00-7000-8000-000000000004', 'baches'),
        ('019af5a0-6c00-7000-8000-000000000004', 'alumbrado publico'),
        ('019af5a0-6c00-7000-8000-000000000004', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000004', 'seguridad vial'),
        ('019af5a0-6c00-7000-8000-000000000004', 'reportes'),
        ('019af5a0-6c00-7000-8000-000000000004', 'noche'),
        ('019af5a0-6c00-7000-8000-000000000005', 'ninez'),
        ('019af5a0-6c00-7000-8000-000000000007', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000012', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000012', 'animales'),
        ('019af5a0-6c00-7000-8000-000000000014', 'ninez'),
        ('019af5a0-6c00-7000-8000-000000000015', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000017', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000018', 'ninez'),
        ('019af5a0-6c00-7000-8000-000000000018', 'buses'),
        ('019af5a0-6c00-7000-8000-000000000021', 'ninez'),
        ('019af5a0-6c00-7000-8000-000000000022', 'accesibilidad'),
        ('019af5a0-6c00-7000-8000-000000000025', 'sin respuesta'),
        ('019af5a0-6c00-7000-8000-000000000026', 'alumbrado publico')
) AS tagged (problem_id, folded)
JOIN problems ON problems.id = tagged.problem_id
JOIN tags ON tags.folded = tagged.folded
WHERE NOT EXISTS (SELECT FROM problem_tags WHERE problem_id = problems.id)
ON CONFLICT DO NOTHING;

-- What `backend tag refuse --tag groseria` and `backend tag merge --from huecos --into baches`
-- leave: "grosería" is refused in any spelling, and "huecos" typed on a form is stored as
-- "baches". No post carries either, and neither has a row in `tags`: a local one keeps them
-- from being written.
INSERT INTO refused_tags (folded)
SELECT 'groseria'
WHERE NOT EXISTS (SELECT FROM tags WHERE folded = 'groseria')
ON CONFLICT DO NOTHING;
INSERT INTO merged_tags (folded, display)
SELECT 'huecos', 'baches'
WHERE NOT EXISTS (SELECT FROM tags WHERE folded = 'huecos')
ON CONFLICT DO NOTHING;

-- The searched words (spec #311, "Search"), written as the repository's `classify` writes them
-- after a post or an edit: the Categories' names in the list's order, then the Tags' display
-- forms by folded form, joined by spaces. A copy of the rows above, so this is an UPDATE, as only
-- the one for the Solutions at the end of this file is too, and it rewrites the same words on
-- every run; a schema test rebuilds both from the tables and compares (tests/schema.rs). The
-- search checks look for two of them:
-- - `niñez`: a Tag of 5, 14, 18 and 21, in no title, description or Place; `ninez` finds them.
-- - `gobierno`: in the name of "Trámites y gobierno" alone, the Category of 2 and 17, and in
--   no title, description or Place. It finds Solutions too, as said below.
-- Only the sample Problems this file added, whose fixed keys run from 1 to 26 and no other
-- Problem's falls between: a Problem posted locally keeps what the repository wrote.
UPDATE problems
SET classification = concat_ws(' ',
    (SELECT string_agg(name, ' ' ORDER BY position)
     FROM problem_categories JOIN categories ON slug = category_slug
     WHERE problem_id = problems.id),
    (SELECT string_agg(display, ' ' ORDER BY folded)
     FROM problem_tags JOIN tags ON id = tag_id
     WHERE problem_id = problems.id))
WHERE id BETWEEN '019af5a0-6c00-7000-8000-000000000001' AND '019af5a0-6c00-7000-8000-000000000026';

-- Every state of Solutions shows locally (spec #333, "Locally"), and the site checks of their
-- pages may count on each. The sample Solutions keep the same numbers on every machine, 1 upward
-- in order of creation:
-- - 1 addresses only the Hidden 3, said while that was shown, so its page says that its Problems
--   are gone.
-- - 2 addresses two Problems, 1 and 18, with a licence and Where to use it, on GitHub, and its
--   description has two paragraphs.
-- - 3 was edited after it was posted. It has a licence and nowhere to use it, in a subgroup of
--   GitLab.com.
-- - 4 was posted by nobody, its Member having left, so only a maintainer removes it. It has no
--   licence, as Codeberg reports none, and it has Where to use it.
-- - 5 has neither a licence nor Where to use it. It addresses 2 and 20.
-- - 6 is Hidden: vecina alone sees its page, marked so on her Public page, and 4, the only
--   Problem it addresses, shows no Solution.
-- - 7 to 22 follow below, for the lists and the search.
-- - 15, one of those, was posted together with the Problem 26: same poster, same moment, same
--   Categories and Tags.
-- And of the Problems: 1 has three Solutions, 2, 3 and 4; 4, 5, 6 and 12 show none; and the rest
-- have one, the Hidden 3 among them, which vecina alone sees.
-- vecina posted 1, 2 and 6, and tendera 3, 5 and 7 to 22; ciclista posted none.
-- 2 has two Images, which `seed-pictures` puts there, so vecina may add one more; the rest have
-- none. The Categories, Tags and Votes of each are at the end of this file.
--
-- The Repositories are invented, and each is one the sample adapter answers for with the same
-- host, id, path and licence (sample_hosts.rs in the `api` crate); a test holds the two together.
-- So pasting the address of any but the Hidden 6 on another Problem leads to the confirmation. That
-- adapter knows others that are no Solution here, for posting one: CONTRIBUTING.md lists them all.
-- A row is skipped when its number or its Repository is taken locally, as a Problem's is, and when
-- it was Removed locally: its number is never given again, and the record a removal leaves is one
-- per number, so a sample that came back could not be removed a second time.
INSERT INTO solutions (
    id, number, host, host_repository_id, path, licence, name, description, where_to_use,
    posted_by, created_at, updated_at, edited_at, hidden_at, hidden_reason
)
SELECT seeded.*
FROM (
    VALUES
        (
            '019af5a0-6c00-7000-8000-0000000000e1'::uuid,
            1,
            'github.com', 900000101, 'minka-ec/cuaderno-de-feria', 'MIT',
            'Cuaderno de la feria',
            'Reemplaza el cuaderno de ventas por una hoja en el teléfono que funciona sin conexión.',
            'https://feria.example.org',
            '019af5a0-6c00-7000-8000-0000000000a1'::uuid,
            '2026-11-21 18:00:00-05'::timestamptz,
            '2026-11-21 18:00:00-05'::timestamptz,
            NULL::timestamptz,
            NULL::timestamptz, NULL
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e2',
            2,
            'github.com', 900000102, 'minka-ec/buses-en-vivo', 'AGPL-3.0',
            'Buses en vivo',
            'Muestra en un mapa por dónde va cada bus, con la posición que comparten los pasajeros desde su teléfono.

También avisa cuando el bus está a dos paradas, para salir de casa a tiempo.',
            'https://buses.example.org/quito',
            '019af5a0-6c00-7000-8000-0000000000a1',
            '2026-12-12 08:00:00-05',
            '2026-12-12 08:00:00-05',
            NULL,
            NULL, NULL
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e3',
            3,
            'gitlab.com', 90000101, 'minka-ec/movilidad/paradas', 'GPL-3.0',
            'Paradas de Quito',
            'Reúne las paradas y los horarios de cada línea en datos abiertos que otras aplicaciones pueden usar.',
            NULL,
            '019af5a0-6c00-7000-8000-0000000000a2',
            '2026-12-12 09:00:00-05',
            '2026-12-13 10:30:00-05',
            '2026-12-13 10:30:00-05',
            NULL, NULL
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e4',
            4,
            'codeberg.org', 9000101, 'minka-ec/rutas-a-pie', NULL,
            'Rutas a pie',
            'Calcula cuánto se tarda en llegar caminando y lo compara con esperar el próximo bus.',
            'https://rutas.example.org',
            NULL,
            '2026-12-12 10:00:00-05',
            '2026-12-12 10:00:00-05',
            NULL,
            NULL, NULL
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e5',
            5,
            'github.com', 900000103, 'minka-ec/fila-virtual', NULL,
            'Fila virtual',
            'Reparte los cupos del día por mensaje de texto, para que nadie tenga que hacer fila.',
            NULL,
            '019af5a0-6c00-7000-8000-0000000000a2',
            '2026-12-12 11:00:00-05',
            '2026-12-12 11:00:00-05',
            NULL,
            NULL, NULL
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e6',
            6,
            'github.com', 900000104, 'minka-ec/baches-a-la-vista', 'Apache-2.0',
            'Baches a la vista',
            'Recibe fotos de los baches y las pone en un mapa con la fecha en que se reportaron.',
            NULL,
            '019af5a0-6c00-7000-8000-0000000000a1',
            '2026-12-12 12:00:00-05',
            '2026-12-12 12:00:00-05',
            NULL,
            '2026-12-13 09:30:00-05', 'other'
        )
) AS seeded (
    id, number, host, host_repository_id, path, licence, name, description, where_to_use,
    posted_by, created_at, updated_at, edited_at, hidden_at, hidden_reason
)
WHERE NOT EXISTS (
    SELECT FROM removed_posts
    WHERE removed_posts.kind = 'solution' AND removed_posts.number = seeded.number
)
ON CONFLICT DO NOTHING;

-- 7 to 22 give the list of Solutions a second page and hold the words the site checks of search look for
-- (spec #333, "Search, in the second pull request"), each held where it is said to be:
-- - `verde`: 17's name, "Punto verde", and neither its Repository's path nor any description.
-- - `yachay`: the name of 8's Repository alone; its own name is "Tareas sin conexión".
-- - `brújula`: 11's description alone, with its accent; `brujula` finds it too.
-- - `mercado`: both kinds, the Problem 8 and the Solution 20, one of each.
-- - `decibeles`: only Solutions, 12's description; no Problem holds it or is similar to it.
-- - `minka`: the owner in the path of every sample Repository, so it finds the 21 Solutions that
--   are not Hidden, more than the 20 of a page, and no Problem.
-- Of the words named above the Problems of this file, `arboles`, `barrio`, `inventario` and
-- `madrugada` are in no Solution, so each finds what it says and Solutions none.
-- None of them is in a Category's name or in a Tag of a Solution, which add words of their own at
-- the end of this file.
--
-- By their own Categories, given at the end of this file: "Movilidad y transporte" holds several
-- Solutions, 2, 3, 4 and more; "Economía y empleo" holds 1 alone, whose only Problem is the
-- Hidden 3; "Otro" holds none, though the Problem 12 is filed under it; and 7 is listed under both
-- "Comunidad y cultura" and "Educación".
--
-- tendera posted 7 to 22, so vecina's Public page stays as it was. None is edited or Hidden, so
-- they are written with the columns they differ in. Skipped as the six above are.
INSERT INTO solutions (
    id, number, host, host_repository_id, path, licence, name, description, where_to_use,
    posted_by, created_at, updated_at
)
SELECT
    id, number, host, host_repository_id, path, licence, name, description, where_to_use,
    '019af5a0-6c00-7000-8000-0000000000a2', posted_at, posted_at
FROM (
    VALUES
        (
            '019af5a0-6c00-7000-8000-0000000000e7'::uuid, 7, 'github.com', 900000105, 'minka-ec/tablon-de-avisos', 'MIT',
            'Tablón de avisos',
            'Publica avisos que la lluvia no borra: una mascota perdida, una clase gratuita, unas llaves encontradas.',
            'https://tablon.example.org', '2026-12-12 15:00:00-05'::timestamptz
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e8', 8, 'github.com', 900000106, 'minka-ec/yachay', 'GPL-3.0',
            'Tareas sin conexión',
            'Descarga las lecciones cuando hay señal y las guarda para estudiar en casa.',
            NULL, '2026-12-12 16:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000e9', 9, 'codeberg.org', 9000102, 'minka-ec/goteras', NULL,
            'Goteras',
            'Anota cada fuga con su foto y su dirección, y avisa a la empresa hasta que alguien responda.',
            NULL, '2026-12-12 17:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000ea', 10, 'gitlab.com', 90000102, 'minka-ec/clima/lluvia-segura', 'AGPL-3.0',
            'Lluvia segura',
            'Mide el nivel de las quebradas con sensores baratos y avisa antes de que se desborden.',
            'https://lluvia.example.org', '2026-12-12 18:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000eb', 11, 'github.com', 900000107, 'minka-ec/nombres-de-calles', 'Apache-2.0',
            'Calles con nombre',
            'Propone un nombre y un número para cada casa, y guía hasta la puerta con la brújula del teléfono.',
            NULL, '2026-12-12 19:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000ec', 12, 'github.com', 900000108, 'minka-ec/hora-de-dormir', NULL,
            'Hora de dormir',
            'Mide los decibeles desde la ventana y guarda un registro para conversar con quien organiza la fiesta.',
            NULL, '2026-12-12 20:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000ed', 13, 'gitlab.com', 90000103, 'minka-ec/huertos/riego-por-turnos', 'GPL-3.0',
            'Riego por turnos',
            'Reparte los días de riego de un huerto y recuerda a cada persona cuándo le toca.',
            NULL, '2026-12-12 21:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000ee', 14, 'codeberg.org', 9000103, 'minka-ec/camino-sin-gradas', NULL,
            'Camino sin gradas',
            'Traza recorridos que evitan gradas y veredas rotas, para quien se mueve en silla de ruedas.',
            'https://gradas.example.org', '2026-12-12 22:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000ef', 15, 'github.com', 900000109, 'minka-ec/cancha-libre', 'MIT',
            'Cancha libre',
            'Reserva la cancha por horas y enciende las luces solo mientras alguien juega.',
            NULL, '2026-12-12 23:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f0', 16, 'github.com', 900000110, 'minka-ec/dia-de-recoleccion', 'AGPL-3.0',
            'Día de recolección',
            'Avisa la noche anterior si pasa el camión y qué se puede sacar.',
            NULL, '2026-12-13 00:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f1', 17, 'github.com', 900000111, 'minka-ec/acopio', NULL,
            'Punto verde',
            'Muestra dónde reciben plástico, vidrio y cartón, y a qué hora abren.',
            'https://acopio.example.org', '2026-12-13 01:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f2', 18, 'codeberg.org', 9000104, 'minka-ec/sombra-para-todos', NULL,
            'Sombra para todos',
            'Calcula dónde poner una banca para que le dé sombra toda la tarde.',
            NULL, '2026-12-13 02:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f3', 19, 'gitlab.com', 90000104, 'minka-ec/espacios/puertas-abiertas', 'MIT',
            'Puertas abiertas',
            'Publica el horario real de cada lugar y deja avisar cuando alguien lo encuentra cerrado.',
            NULL, '2026-12-13 03:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f4', 20, 'github.com', 900000112, 'minka-ec/llaves-del-mercado', 'Apache-2.0',
            'Llaves del mercado',
            'Lleva la cuenta de quién abre y quién limpia, para que el servicio esté disponible todo el día.',
            NULL, '2026-12-13 04:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f5', 21, 'github.com', 900000113, 'minka-ec/ramas-caidas', 'MIT',
            'Ramas caídas',
            'Recibe la foto de una rama en la vereda y pide a la cuadrilla más cercana que la retire.',
            NULL, '2026-12-13 05:00:00-05'
        ),
        (
            '019af5a0-6c00-7000-8000-0000000000f6', 22, 'github.com', 900000114, 'minka-ec/cruce-seguro', NULL,
            'Cruce seguro',
            'Cuenta cuántas personas cruzan en cada esquina, para pedir un paso cebra donde más falta hace.',
            NULL, '2026-12-13 06:00:00-05'
        )
) AS seeded (
    id, number, host, host_repository_id, path, licence, name, description, where_to_use,
    posted_at
)
WHERE NOT EXISTS (
    SELECT FROM removed_posts
    WHERE removed_posts.kind = 'solution' AND removed_posts.number = seeded.number
)
ON CONFLICT DO NOTHING;

-- Past the highest number, never back, as for the Problems.
SELECT setval(
    'solutions_number_seq',
    greatest((SELECT max(number) FROM solutions), (SELECT last_value FROM solutions_number_seq))
);

-- What each addresses. The first statement about a Solution is its poster's, or nobody's once
-- they left; the second, of 2 and of 5, is another Member's, who may undo it, and that of 7 is its
-- poster's too:
-- - tendera said that vecina's 2 addresses 18, so logged in as her 18's page shows the button.
-- - vecina said that tendera's 5 addresses 20, so logged in as her 20's page shows it; 1's page
--   does too, beside her own 2, since that one addresses another Problem.
-- No statement is logged in `address_statements`, so nobody is nearer its cap.
-- Only a sample Solution this file added that addresses nothing yet, so a statement a Member undid
-- locally does not come back.
INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
SELECT solutions.id, problems.id, said.said_by, said.said_at
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-0000000000e1'::uuid, '019af5a0-6c00-7000-8000-000000000003'::uuid, '019af5a0-6c00-7000-8000-0000000000a1'::uuid, '2026-11-21 18:00:00-05'::timestamptz),
        ('019af5a0-6c00-7000-8000-0000000000e2', '019af5a0-6c00-7000-8000-000000000001', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-12 08:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e2', '019af5a0-6c00-7000-8000-000000000018', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 13:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e3', '019af5a0-6c00-7000-8000-000000000001', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 09:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e4', '019af5a0-6c00-7000-8000-000000000001', NULL, '2026-12-12 10:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e5', '019af5a0-6c00-7000-8000-000000000002', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 11:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e5', '019af5a0-6c00-7000-8000-000000000020', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-12 14:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e6', '019af5a0-6c00-7000-8000-000000000004', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-12 12:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e7', '019af5a0-6c00-7000-8000-000000000023', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 15:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e7', '019af5a0-6c00-7000-8000-000000000014', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 08:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e8', '019af5a0-6c00-7000-8000-000000000021', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 16:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e9', '019af5a0-6c00-7000-8000-000000000015', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 17:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ea', '019af5a0-6c00-7000-8000-000000000025', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 18:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000eb', '019af5a0-6c00-7000-8000-000000000017', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 19:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ec', '019af5a0-6c00-7000-8000-000000000016', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 20:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ed', '019af5a0-6c00-7000-8000-000000000019', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 21:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ee', '019af5a0-6c00-7000-8000-000000000022', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 22:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ef', '019af5a0-6c00-7000-8000-000000000026', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-12 23:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f0', '019af5a0-6c00-7000-8000-000000000011', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 00:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f1', '019af5a0-6c00-7000-8000-000000000024', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 01:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f2', '019af5a0-6c00-7000-8000-000000000009', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 02:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f3', '019af5a0-6c00-7000-8000-000000000010', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 03:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f4', '019af5a0-6c00-7000-8000-000000000008', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 04:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f5', '019af5a0-6c00-7000-8000-000000000007', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 05:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f6', '019af5a0-6c00-7000-8000-000000000013', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-13 06:00:00-05')
) AS said (solution_id, problem_id, said_by, said_at)
JOIN solutions ON solutions.id = said.solution_id
JOIN problems ON problems.id = said.problem_id
WHERE NOT EXISTS (SELECT FROM solution_addresses_problem WHERE solution_id = solutions.id)
ON CONFLICT DO NOTHING;

-- What the sample Solutions carry of their own (spec #402, "What a Solution gains"; ADR 0027),
-- independent of the Problems they address. Each is filed under one to three Categories, but 12:
-- - 12 is under none and carries no Tag, as one posted by the release before Categories is after a
--   rollback. The Problem it addresses, 16, has none either. Two Votes put it among the most
--   voted, so every page that shows a Solution is seen showing one with no Category.
-- - 4 is under three, two of which the Problem it addresses is not under.
-- - 15 has those of the Problem 26, posted with it.
-- - 1 is under "Economía y empleo", which no other Solution is, though only vecina sees its Problem.
-- - None is under "Otro".
-- As for a Problem, only a sample this file added that is filed under nothing yet.
INSERT INTO solution_categories (solution_id, category_slug)
SELECT solutions.id, filed.category_slug
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-0000000000e1'::uuid, 'economia'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000e3', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000e3', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000e4', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000e4', 'salud'),
        ('019af5a0-6c00-7000-8000-0000000000e4', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-0000000000e5', 'salud'),
        ('019af5a0-6c00-7000-8000-0000000000e5', 'tramites'),
        ('019af5a0-6c00-7000-8000-0000000000e6', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000e6', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000e7', 'comunidad'),
        ('019af5a0-6c00-7000-8000-0000000000e7', 'educacion'),
        ('019af5a0-6c00-7000-8000-0000000000e8', 'educacion'),
        ('019af5a0-6c00-7000-8000-0000000000e9', 'servicios-basicos'),
        ('019af5a0-6c00-7000-8000-0000000000ea', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-0000000000ea', 'seguridad'),
        ('019af5a0-6c00-7000-8000-0000000000eb', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000eb', 'tramites'),
        ('019af5a0-6c00-7000-8000-0000000000ed', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-0000000000ed', 'comunidad'),
        ('019af5a0-6c00-7000-8000-0000000000ee', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000ee', 'salud'),
        ('019af5a0-6c00-7000-8000-0000000000ef', 'seguridad'),
        ('019af5a0-6c00-7000-8000-0000000000ef', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000f0', 'basura'),
        ('019af5a0-6c00-7000-8000-0000000000f1', 'basura'),
        ('019af5a0-6c00-7000-8000-0000000000f1', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-0000000000f2', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000f2', 'salud'),
        ('019af5a0-6c00-7000-8000-0000000000f3', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000f3', 'comunidad'),
        ('019af5a0-6c00-7000-8000-0000000000f4', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000f4', 'comunidad'),
        ('019af5a0-6c00-7000-8000-0000000000f5', 'espacio-publico'),
        ('019af5a0-6c00-7000-8000-0000000000f5', 'medio-ambiente'),
        ('019af5a0-6c00-7000-8000-0000000000f6', 'movilidad'),
        ('019af5a0-6c00-7000-8000-0000000000f6', 'seguridad')
) AS filed (solution_id, category_slug)
JOIN solutions ON solutions.id = filed.solution_id
WHERE NOT EXISTS (SELECT FROM solution_categories WHERE solution_id = solutions.id)
ON CONFLICT DO NOTHING;

-- Tags from the one pool, so that each case shows:
-- - `mapas`, `sin conexión` and `datos abiertos` are carried by Solutions alone, and `fotos` by the
--   Hidden 6 alone, so nobody but its poster, vecina, may see it on a post.
-- - `buses`, `turnos`, `accesibilidad` and others are carried by a Problem and a Solution, and
--   `alumbrado público` by the two posted together, 15 and the Problem 26.
-- - 2 carries six, the most a post may, and many carry none.
-- Joined by folded form, and only a sample that carries none yet, as for a Problem.
INSERT INTO solution_tags (solution_id, tag_id)
SELECT solutions.id, tags.id
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-0000000000e1'::uuid, 'sin conexion'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'accesibilidad'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'buses'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'datos abiertos'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'mapas'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'noche'),
        ('019af5a0-6c00-7000-8000-0000000000e2', 'reportes'),
        ('019af5a0-6c00-7000-8000-0000000000e3', 'buses'),
        ('019af5a0-6c00-7000-8000-0000000000e3', 'datos abiertos'),
        ('019af5a0-6c00-7000-8000-0000000000e4', 'mapas'),
        ('019af5a0-6c00-7000-8000-0000000000e5', 'turnos'),
        ('019af5a0-6c00-7000-8000-0000000000e6', 'baches'),
        ('019af5a0-6c00-7000-8000-0000000000e6', 'fotos'),
        ('019af5a0-6c00-7000-8000-0000000000e8', 'sin conexion'),
        ('019af5a0-6c00-7000-8000-0000000000ed', 'turnos'),
        ('019af5a0-6c00-7000-8000-0000000000ee', 'accesibilidad'),
        ('019af5a0-6c00-7000-8000-0000000000ee', 'mapas'),
        ('019af5a0-6c00-7000-8000-0000000000ef', 'alumbrado publico')
) AS tagged (solution_id, folded)
JOIN solutions ON solutions.id = tagged.solution_id
JOIN tags ON tags.folded = tagged.folded
WHERE NOT EXISTS (SELECT FROM solution_tags WHERE solution_id = solutions.id)
ON CONFLICT DO NOTHING;

-- The words those add to search, written as the Problems' are above. Two show it, each held by no
-- sample's name, Repository path or description:
-- - `gobierno`: the Category of the Solutions 5 and 11, and of the Problems 2 and 17.
-- - `accesibilidad`: a Tag of the Solutions 2 and 14, and of the Problem 22.
-- Only the sample Solutions, by their fixed keys.
UPDATE solutions
SET classification = concat_ws(' ',
    (SELECT string_agg(categories.name, ' ' ORDER BY position)
     FROM solution_categories JOIN categories ON slug = category_slug
     WHERE solution_id = solutions.id),
    (SELECT string_agg(display, ' ' ORDER BY folded)
     FROM solution_tags JOIN tags ON tags.id = tag_id
     WHERE solution_id = solutions.id))
WHERE id BETWEEN '019af5a0-6c00-7000-8000-0000000000e1' AND '019af5a0-6c00-7000-8000-0000000000f6';

-- Votes that order the sample Solutions otherwise than by newest, with ties: 4 has 3; 12 and 2
-- have 2; 20, 15, 8 and 1 have 1; the rest none. So seven have one, more than the six a section of
-- the home page shows, and the oldest of the last tie, 1, is the one left out. Of the three that
-- address the Problem 1, said in the order 2, 3, 4, the most voted is the last said.
-- vecina voted for 4, 12 and 20 and not for the others, so logged in as her a list shows
-- Solutions she voted for and Solutions she did not. The Hidden 6 has none.
INSERT INTO solution_votes (solution_id, member_id, cast_at)
SELECT solutions.id, cast_votes.member_id, cast_votes.cast_at
FROM (
    VALUES
        ('019af5a0-6c00-7000-8000-0000000000e4'::uuid, '019af5a0-6c00-7000-8000-0000000000a1'::uuid, '2026-12-14 08:00:00-05'::timestamptz),
        ('019af5a0-6c00-7000-8000-0000000000e4', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-14 09:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e4', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-14 10:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e2', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-14 11:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e2', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-14 12:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ec', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-14 13:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ec', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-14 14:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000f4', '019af5a0-6c00-7000-8000-0000000000a1', '2026-12-14 15:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000ef', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-14 16:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e8', '019af5a0-6c00-7000-8000-0000000000a2', '2026-12-14 17:00:00-05'),
        ('019af5a0-6c00-7000-8000-0000000000e1', '019af5a0-6c00-7000-8000-0000000000a3', '2026-12-14 18:00:00-05')
) AS cast_votes (solution_id, member_id, cast_at)
JOIN solutions ON solutions.id = cast_votes.solution_id
ON CONFLICT DO NOTHING;

-- Threads of Comments in every state (spec #480, "Local stack and docs"), under four Posts. No
-- other has any, so a page with no thread shows too:
-- - The Problem 1, vecina's, and the Solution 2, vecina's too, each have every state: a Comment
--   with Replies, one by whoever posted the Post, one posted by nobody, an edited one, one with
--   links, and the four of the spec's table "What each reader sees of a Comment that is not simply
--   there": Hidden with a Reply in view, Hidden with none, a placeholder with a Reply in view, and
--   a placeholder whose only Reply is Hidden.
--   - The Hidden ones directly under 1 are vecina's, so logged in as her they show marked
--     "Oculto", in place.
--   - Those directly under 2 are tendera's, so she reads there what everyone else does. The Reply
--     under the second was Hidden together with it, and every other for its own reason.
-- - The Problem 4 has 23 Comments directly under it, more than the 20 of a page.
-- - The Problem 11 has one Comment with 100 Replies, the most it may have.
--
-- `key` ends the row's fixed id and orders the rows as they were written, so on a database seeded
-- for the first time it is the Comment's number too: `/problemas/<address>/comentarios/7` is the
-- same one on every machine. The number itself is the sequence's, never named here, so a sample
-- takes none that a Comment written locally has, and the next one written gets a fresh one.
-- `post` and `posted_by` are how the ids of the sample Posts and Members end.
--
-- One statement, since a thread is added whole or not at all: only to a sample Post that has no
-- Comment and no record of a removed one, so running this again changes nothing, takes no number,
-- and brings back none that was Removed locally on its own.
INSERT INTO comments (
    id, problem_id, solution_id, replies_to, text, posted_by, written_at, edited_at,
    hidden_at, hidden_reason, hidden_with_comment
)
SELECT
    ('019af5a0-6c00-7000-8000-00000c' || lpad(seeded.key::text, 6, '0'))::uuid,
    problems.id,
    solutions.id,
    ('019af5a0-6c00-7000-8000-00000c' || lpad(seeded.replies_to::text, 6, '0'))::uuid,
    seeded.text,
    ('019af5a0-6c00-7000-8000-0000000000' || seeded.posted_by)::uuid,
    seeded.written_at, seeded.edited_at,
    seeded.hidden_at, seeded.hidden_reason, seeded.hidden_with_comment
FROM (
    VALUES
        (
            1, '01', NULL::int, 'a2'::text,
            'En la parada de La Marín esperé cuarenta minutos el martes. ¿A alguien más le pasa?'::text,
            '2026-12-14 08:00:00-05'::timestamptz, NULL::timestamptz, NULL::timestamptz, NULL::text, false
        ),
        (
            2, '01', 1, 'a3',
            'A mí me pasa en El Ejido, sobre todo después de las siete de la noche.',
            '2026-12-14 08:20:00-05', NULL, NULL, NULL, false
        ),
        (
            3, '01', 1, 'a1',
            'A mí también, por eso publiqué este problema. ¿Qué línea esperabas?',
            '2026-12-14 08:40:00-05', NULL, NULL, NULL, false
        ),
        (
            4, '01', NULL, NULL,
            'En mi ciudad alguien anotaba en una pizarra la hora a la que pasaba cada bus.',
            '2026-12-14 09:00:00-05', NULL, NULL, NULL, false
        ),
        (
            5, '01', NULL, 'a3',
            'El último bus sale a las diez de la noche, no a las once como dice el letrero.',
            '2026-12-14 09:20:00-05', '2026-12-14 18:30:00-05', NULL, NULL, false
        ),
        (
            6, '01', NULL, 'a2',
            'Los horarios oficiales están en https://horarios.example.org/quito, pero nadie los actualiza.

Los vecinos hicieron otra lista (https://paradas.example.org/lista).',
            '2026-12-14 09:40:00-05', NULL, NULL, NULL, false
        ),
        (
            7, '01', NULL, 'a1',
            'Pregunten por don Luis, el despachador: vive en la casa verde junto a la parada.',
            '2026-12-14 10:00:00-05', NULL, '2026-12-14 20:00:00-05', 'personal-data', false
        ),
        (
            8, '01', 7, 'a2',
            'Mejor en la ventanilla de la cooperativa, que atiende todo el día.',
            '2026-12-14 10:20:00-05', NULL, NULL, NULL, false
        ),
        (
            9, '01', NULL, 'a1',
            'Vendo un teléfono casi nuevo, ideal para seguir los buses.',
            '2026-12-14 10:40:00-05', NULL, '2026-12-14 20:10:00-05', 'spam', false
        ),
        (10, '01', NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
        (
            11, '01', 10, 'a3',
            'Gracias por el dato, no sabía que esa línea ya no pasa por el centro.',
            '2026-12-14 11:20:00-05', NULL, NULL, NULL, false
        ),
        (12, '01', NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
        (
            13, '01', 12, 'a1',
            'Qué comentario tan inútil, mejor no escribas nada.',
            '2026-12-14 12:00:00-05', NULL, '2026-12-14 20:20:00-05', 'offensive-or-illegal', false
        ),
        (
            14, '01', NULL, 'a2',
            '¿Y si cada parada tuviera un letrero con la hora del próximo bus?',
            '2026-12-14 12:20:00-05', NULL, NULL, NULL, false
        ),
        (
            15, 'e2', NULL, 'a3',
            'La probé una semana y acierta casi siempre, pero en los túneles pierde la señal.',
            '2026-12-15 08:00:00-05', NULL, NULL, NULL, false
        ),
        (
            16, 'e2', 15, 'a1',
            'Gracias por probarla. Lo de los túneles está anotado para la próxima versión.',
            '2026-12-15 08:20:00-05', NULL, NULL, NULL, false
        ),
        (
            17, 'e2', NULL, NULL,
            '¿Funciona en un teléfono de hace ocho años?',
            '2026-12-15 08:40:00-05', NULL, NULL, NULL, false
        ),
        (
            18, 'e2', NULL, 'a2',
            'Para instalarla seguí los pasos de https://buses.example.org/ayuda y me tomó cinco minutos.',
            '2026-12-15 09:00:00-05', '2026-12-15 09:30:00-05', NULL, NULL, false
        ),
        (
            19, 'e2', NULL, 'a2',
            'Mi primo conduce la línea 12 y les puede dar su horario, se llama Marco.',
            '2026-12-15 09:20:00-05', NULL, '2026-12-15 19:00:00-05', 'personal-data', false
        ),
        (
            20, 'e2', 19, 'a1',
            'No hace falta: la posición la comparten los pasajeros.',
            '2026-12-15 09:40:00-05', NULL, NULL, NULL, false
        ),
        (
            21, 'e2', NULL, 'a2',
            'Compren recargas en mi tienda, las más baratas del barrio.',
            '2026-12-15 10:00:00-05', NULL, '2026-12-15 19:10:00-05', 'spam', false
        ),
        (
            22, 'e2', 21, 'a3',
            'Yo también vendo recargas, escríbanme.',
            '2026-12-15 10:20:00-05', NULL, '2026-12-15 19:10:00-05', 'spam', true
        ),
        (23, 'e2', NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
        (
            24, 'e2', 23, 'a3',
            'A mí me pasó lo mismo y se arregló al actualizarla.',
            '2026-12-15 11:00:00-05', NULL, NULL, NULL, false
        ),
        (25, 'e2', NULL, NULL, NULL, NULL, NULL, NULL, NULL, false),
        (
            26, 'e2', 25, 'a2',
            'No sabes de lo que hablas, aprende a usar un teléfono.',
            '2026-12-15 11:40:00-05', NULL, '2026-12-15 19:20:00-05', 'offensive-or-illegal', false
        ),
        (
            27, '04', NULL, 'a2',
            'En la calle Tarqui hay un bache que ya dañó dos llantas.',
            '2026-12-16 08:00:00-05', NULL, NULL, NULL, false
        ),
        (
            28, '04', NULL, 'a3',
            'En bicicleta es peor: de noche no se ven y no hay por dónde esquivarlos.',
            '2026-12-16 09:00:00-05', NULL, NULL, NULL, false
        ),
        (
            29, '04', NULL, 'a2',
            'La luminaria de la esquina de mi tienda lleva tres meses apagada.',
            '2026-12-16 10:00:00-05', NULL, NULL, NULL, false
        ),
        (
            30, '04', NULL, 'a1',
            '¿Alguien sabe a qué oficina hay que escribir por las luminarias?',
            '2026-12-16 11:00:00-05', NULL, NULL, NULL, false
        ),
        (
            31, '04', NULL, 'a3',
            'Yo llamé a la empresa eléctrica y me pidieron el número del poste.',
            '2026-12-16 12:00:00-05', NULL, NULL, NULL, false
        ),
        (
            32, '04', NULL, 'a2',
            'El número está pintado a media altura, pero en muchos ya se borró.',
            '2026-12-16 13:00:00-05', NULL, NULL, NULL, false
        ),
        (
            33, '04', NULL, 'a3',
            'Sería útil una foto con la ubicación, así nadie tiene que buscar el poste.',
            '2026-12-16 14:00:00-05', NULL, NULL, NULL, false
        ),
        (
            34, '04', NULL, 'a1',
            'Una foto con la fecha también sirve para mostrar cuánto tiempo pasa.',
            '2026-12-16 15:00:00-05', NULL, NULL, NULL, false
        ),
        (
            35, '04', NULL, 'a2',
            'En la avenida taparon un bache y a la semana se volvió a abrir.',
            '2026-12-16 16:00:00-05', NULL, NULL, NULL, false
        ),
        (
            36, '04', NULL, 'a3',
            'Los que están junto a las alcantarillas son los más peligrosos.',
            '2026-12-16 17:00:00-05', NULL, NULL, NULL, false
        ),
        (
            37, '04', NULL, 'a2',
            'Cuando llueve se llenan de agua y parecen un charco cualquiera.',
            '2026-12-16 18:00:00-05', NULL, NULL, NULL, false
        ),
        (
            38, '04', NULL, 'a1',
            'Hice una lista de los de mi cuadra y conté once.',
            '2026-12-16 19:00:00-05', NULL, NULL, NULL, false
        ),
        (
            39, '04', NULL, 'a3',
            'En la ciclovía conté cuatro entre el parque y el puente.',
            '2026-12-17 08:00:00-05', NULL, NULL, NULL, false
        ),
        (
            40, '04', NULL, 'a2',
            'Una vecina puso una llanta vieja dentro de uno para que se viera.',
            '2026-12-17 09:00:00-05', NULL, NULL, NULL, false
        ),
        (
            41, '04', NULL, 'a3',
            'Eso ayuda de día, pero de noche es otro obstáculo.',
            '2026-12-17 10:00:00-05', NULL, NULL, NULL, false
        ),
        (
            42, '04', NULL, 'a1',
            'Lo que falta es saber si alguien recibió el reporte.',
            '2026-12-17 11:00:00-05', NULL, NULL, NULL, false
        ),
        (
            43, '04', NULL, 'a2',
            'A mí me dieron un número de trámite y nunca pude consultarlo.',
            '2026-12-17 12:00:00-05', NULL, NULL, NULL, false
        ),
        (
            44, '04', NULL, 'a3',
            'Con un mapa abierto veríamos cuáles ya están reportados.',
            '2026-12-17 13:00:00-05', NULL, NULL, NULL, false
        ),
        (
            45, '04', NULL, 'a2',
            'Y no llamaríamos veinte personas por la misma luminaria.',
            '2026-12-17 14:00:00-05', NULL, NULL, NULL, false
        ),
        (
            46, '04', NULL, 'a1',
            'También ayudaría a saber qué calles evitar con un coche de bebé.',
            '2026-12-17 15:00:00-05', NULL, NULL, NULL, false
        ),
        (
            47, '04', NULL, 'a3',
            'Ayer arreglaron el de la entrada del puente, por fin.',
            '2026-12-17 16:00:00-05', NULL, NULL, NULL, false
        ),
        (
            48, '04', NULL, 'a2',
            'El de la calle Tarqui sigue igual.',
            '2026-12-17 17:00:00-05', NULL, NULL, NULL, false
        ),
        (
            49, '04', NULL, 'a1',
            'Sigamos anotando aquí los que falten.',
            '2026-12-17 18:00:00-05', NULL, NULL, NULL, false
        ),
        (
            50, '11', NULL, 'a2',
            '¿Qué día pasó el camión por tu casa esta semana? Respondan con el número de la casa.',
            '2026-12-18 08:00:00-05', NULL, NULL, NULL, false
        )
    UNION ALL
    -- The 100 Replies, half an hour apart, by the three Members in turns.
    SELECT
        50 + house, '11', 50, (ARRAY['a1', 'a2', 'a3'])[1 + house % 3],
        format(
            'Casa %s: pasó el %s.',
            house, (ARRAY['lunes', 'martes', 'miércoles', 'jueves', 'viernes'])[1 + house % 5]
        ),
        '2026-12-18 08:00:00-05'::timestamptz + house * interval '30 minutes', NULL,
        NULL, NULL, false
    FROM generate_series(1, 100) AS house
) AS seeded (
    key, post, replies_to, posted_by, text, written_at, edited_at,
    hidden_at, hidden_reason, hidden_with_comment
)
LEFT JOIN problems ON problems.id = ('019af5a0-6c00-7000-8000-0000000000' || seeded.post)::uuid
LEFT JOIN solutions ON solutions.id = ('019af5a0-6c00-7000-8000-0000000000' || seeded.post)::uuid
WHERE num_nonnulls(problems.id, solutions.id) = 1
  AND NOT EXISTS (
      SELECT FROM comments
      WHERE comments.problem_id = problems.id OR comments.solution_id = solutions.id
  )
  AND NOT EXISTS (
      SELECT FROM removed_comments
      WHERE (post_kind = 'problem' AND post_number = problems.number)
         OR (post_kind = 'solution' AND post_number = solutions.number)
  )
ORDER BY seeded.key;

-- The record each removal above left beside its placeholder, by the placeholder's own number: two
-- were Removed by the Member who posted them, and two by a maintainer.
INSERT INTO removed_comments (
    number, post_kind, post_number, written_at, removed_at, removed_reason
)
SELECT
    comments.number,
    CASE WHEN problems.id IS NULL THEN 'solution' ELSE 'problem' END,
    coalesce(problems.number, solutions.number),
    removed.written_at, removed.removed_at, removed.removed_reason
FROM (
    VALUES
        (10, '2026-12-14 11:00:00-05'::timestamptz, '2026-12-14 21:00:00-05'::timestamptz, NULL),
        (12, '2026-12-14 11:40:00-05', '2026-12-14 21:10:00-05', 'offensive-or-illegal'),
        (23, '2026-12-15 10:40:00-05', '2026-12-15 20:00:00-05', NULL),
        (25, '2026-12-15 11:20:00-05', '2026-12-15 20:10:00-05', 'offensive-or-illegal')
) AS removed (key, written_at, removed_at, removed_reason)
JOIN comments
    ON comments.id = ('019af5a0-6c00-7000-8000-00000c' || lpad(removed.key::text, 6, '0'))::uuid
LEFT JOIN problems ON problems.id = comments.problem_id
LEFT JOIN solutions ON solutions.id = comments.solution_id
WHERE comments.text IS NULL
ON CONFLICT DO NOTHING;

-- Votes on the sample Comments (spec #516, "Local stack"), so that each case shows:
-- - The Problem 1's thread reads otherwise than it was written: 14, the last written, has 3 and
--   comes first; 5 and 6 are tied at 2, so the older of them comes first; then 1, with 1; the rest
--   have none. The Reply 2 has 3, more than the 1 above it, which it does not move.
-- - Under the Solution 2, 18 has 1, so it comes before 15, and the Hidden 19 holds 2, cast before
--   it was Hidden: its line tells no count and stands among the places with none until
--   `backend comment unhide --number 19` puts it first.
-- - Under the Problem 4, 27 has 2 and 28 has 1, the two written first, and the other 21 none, so
--   its pages hold the Comments they would with no Vote at all.
-- vecina voted for 14, 27, the Reply 2 and the Hidden 19, and for no other, so logged in as her
-- the thread of the Problem 1 shows Comments she voted for and Comments she did not.
--
-- `key` is that of the Comments above. One that is no longer there, or was Removed and left a
-- placeholder, takes none.
INSERT INTO comment_votes (comment_id, member_id, cast_at)
SELECT
    comments.id,
    ('019af5a0-6c00-7000-8000-0000000000' || cast_votes.member)::uuid,
    cast_votes.cast_at
FROM (
    VALUES
        (1, 'a3', '2026-12-14 13:00:00-05'::timestamptz),
        (2, 'a1', '2026-12-14 13:10:00-05'),
        (2, 'a2', '2026-12-14 13:20:00-05'),
        (2, 'a3', '2026-12-14 13:30:00-05'),
        (5, 'a2', '2026-12-14 13:40:00-05'),
        (5, 'a3', '2026-12-14 13:50:00-05'),
        (6, 'a2', '2026-12-14 14:00:00-05'),
        (6, 'a3', '2026-12-14 14:10:00-05'),
        (14, 'a1', '2026-12-14 14:20:00-05'),
        (14, 'a2', '2026-12-14 14:30:00-05'),
        (14, 'a3', '2026-12-14 14:40:00-05'),
        (18, 'a3', '2026-12-15 12:00:00-05'),
        (19, 'a1', '2026-12-15 12:10:00-05'),
        (19, 'a3', '2026-12-15 12:20:00-05'),
        (27, 'a1', '2026-12-18 09:00:00-05'),
        (27, 'a3', '2026-12-18 09:10:00-05'),
        (28, 'a2', '2026-12-18 09:20:00-05')
) AS cast_votes (key, member, cast_at)
JOIN comments
    ON comments.id = ('019af5a0-6c00-7000-8000-00000c' || lpad(cast_votes.key::text, 6, '0'))::uuid
WHERE comments.text IS NOT NULL
ON CONFLICT DO NOTHING;
