-- Sample Problems, Members and Votes for local development only; production gets no seed data
-- (ADR 0007). Applied by `just dev`, `just db-reset` and `just seed`. Idempotent: every row has a
-- fixed key, fixed timestamps and, for a Problem, a fixed number, so running it again leaves the
-- same rows. It never updates a row, so a database seeded by an older version of this file
-- keeps the old rows; `just db-reset` loads these.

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
-- ciclista posted none. Four have a Place and two do not.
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

-- Naming the numbers leaves the sequence behind them: move it past the highest, never back.
SELECT setval(
    'problems_number_seq',
    greatest((SELECT max(number) FROM problems), (SELECT last_value FROM problems_number_seq))
);

-- Votes that give the sample Problems different counts, so both orders of the list show
-- something locally: 1 has 3, 2 and 4 tie at 2 (4, the newer, comes first), 5 has 1, and 6
-- and the Hidden 3 have none. vecina voted for 1 and 4 and not for the others, so logged in as
-- her the list shows Problems she voted for and Problems she did not.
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
