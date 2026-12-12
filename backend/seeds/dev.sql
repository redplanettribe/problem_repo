-- Sample Problems and one Member for local development only; production gets no seed data (ADR 0007).
-- Applied by `just dev`, `just db-reset` and `just seed`. Idempotent: every row has a fixed id,
-- fixed timestamps and, for a Problem, a fixed number, so running it again leaves the same rows.

-- One Member to log in as on the local stack: ask for a Login code for vecina@example.test at
-- /entrar and read it in the backend's logs (`LOGIN_CODE_SENDER=log`). She consented to the
-- Privacy notice version in force, `CONSENT_VERSION` in the `api` crate; a test holds the two
-- together.
INSERT INTO members (id, username, username_folded, consented_at, consent_version)
VALUES (
    '019af5a0-6c00-7000-8000-0000000000a1',
    'vecina',
    'vecina',
    '2026-12-01 09:00:00-05',
    2
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO logins (issuer, subject, member_id)
VALUES ('email', 'vecina@example.test', '019af5a0-6c00-7000-8000-0000000000a1')
ON CONFLICT (issuer, subject) DO NOTHING;

-- The sample Problems keep the same numbers on every machine, 1 upward in order of creation, so
-- a local address works for everyone (ADR 0018). vecina posted them all; two have a Place and two
-- do not.
INSERT INTO problems (id, number, title, description, place, posted_by, created_at, updated_at)
VALUES
    (
        '019af5a0-6c00-7000-8000-000000000001',
        1,
        'Horarios de buses en tiempo real',
        'Quienes usan el transporte público en Quito no saben cuándo llega el próximo bus y pierden tiempo esperando en la parada.',
        'Quito',
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-02 08:30:00-05',
        '2026-11-02 08:30:00-05'
    ),
    (
        '019af5a0-6c00-7000-8000-000000000002',
        2,
        'Turnos en centros de salud del barrio',
        'Para conseguir un turno en el centro de salud hay que hacer fila desde la madrugada, sin saber si quedarán cupos.',
        'Chillogallo, Quito',
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-10 14:15:00-05',
        '2026-11-10 14:15:00-05'
    ),
    (
        '019af5a0-6c00-7000-8000-000000000003',
        3,
        'Inventario compartido de la feria',
        'Las vendedoras de la feria llevan sus ventas en cuadernos y no pueden saber qué productos se acaban cada semana.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-11-21 10:00:00-05',
        '2026-11-21 10:00:00-05'
    ),
    (
        '019af5a0-6c00-7000-8000-000000000004',
        4,
        'Reportar baches y luminarias dañadas',
        'Los vecinos ven baches y luminarias dañadas, pero no tienen una forma sencilla de reportarlos y seguir su arreglo.',
        NULL,
        '019af5a0-6c00-7000-8000-0000000000a1',
        '2026-12-01 19:45:00-05',
        '2026-12-01 19:45:00-05'
    )
ON CONFLICT (id) DO NOTHING;

-- Naming the numbers leaves the sequence behind them: move it past the highest, never back.
SELECT setval(
    'problems_number_seq',
    greatest((SELECT max(number) FROM problems), (SELECT last_value FROM problems_number_seq))
);
