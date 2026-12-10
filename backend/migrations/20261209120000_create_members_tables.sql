-- Every table Member login needs (spec #120), so the later slices only add code. All are new and
-- no deployed code reads them, so none needs an expand/contract split (ADR 0007).
--
-- The schema holds the keys and the references. The rules a person can break (what a Username
-- may contain, how an address is trimmed and lowercased, the limits) live in the `domain` crate,
-- which also issues the Member ids and passes in every time, so those columns have no default.

-- A Member: a person who logged in, picked a Username and consented (GLOSSARY.md, ADR 0014).
-- `username` is shown as typed; `username_folded` is its lowercased, accent-free form, the one
-- uniqueness is checked on (ADR 0013).
CREATE TABLE members (
    id uuid PRIMARY KEY,
    username text NOT NULL,
    username_folded text NOT NULL CONSTRAINT members_username_folded_key UNIQUE,
    consented_at timestamptz NOT NULL,
    consent_version bigint NOT NULL
        CONSTRAINT members_consent_version_not_negative CHECK (consent_version >= 0)
);

-- A Login: one way a Member proves who they are (ADR 0012). For email the subject is the
-- address, trimmed and lowercased. A Member has one Login in v1, which the schema does not
-- enforce, so that a second method needs no migration.
-- Leaving the site deletes a Member's Logins and sessions before the Member (ADR 0017); the
-- references refuse a delete that would skip them rather than cascade it.
-- No timeouts needed, here and below: every table is created empty in this same transaction, so
-- neither a reference to `members` nor an index waits on anything or scans anything.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE TABLE logins (
    issuer text NOT NULL,
    subject text NOT NULL,
    member_id uuid NOT NULL CONSTRAINT logins_member_id_fkey REFERENCES members (id),
    CONSTRAINT logins_pkey PRIMARY KEY (issuer, subject)
);

-- The Logins of one Member: the profile page reads them and leaving the site deletes them.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX logins_member_id_idx ON logins (member_id);

-- A session (ADR 0011): the cookie holds a random token and the row is keyed by its SHA-256
-- hash, so a database leak exposes no live session.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY
        CONSTRAINT sessions_token_hash_is_sha256 CHECK (octet_length(token_hash) = 32),
    member_id uuid NOT NULL CONSTRAINT sessions_member_id_fkey REFERENCES members (id),
    created_at timestamptz NOT NULL,
    last_seen_at timestamptz NOT NULL
);

-- Every session of one Member, which leaving the site ends.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX sessions_member_id_idx ON sessions (member_id);

-- A login attempt, from "send me a code" until a Member exists (ADR 0012), keyed like a session
-- by the hash of the token its own cookie carries (ADR 0015). Once its Login code is verified
-- for an address with no Member it is a Pending login: `verified_at` and `hold_expires_at` are
-- set together, and an attempt verified for an existing Member is deleted instead.
CREATE TABLE login_attempts (
    token_hash bytea PRIMARY KEY
        CONSTRAINT login_attempts_token_hash_is_sha256 CHECK (octet_length(token_hash) = 32),
    address text NOT NULL,
    code_hash bytea NOT NULL,
    tries_left bigint NOT NULL
        CONSTRAINT login_attempts_tries_left_not_negative CHECK (tries_left >= 0),
    code_expires_at timestamptz NOT NULL,
    verified_at timestamptz,
    hold_expires_at timestamptz,
    CONSTRAINT login_attempts_verified_and_held_together
        CHECK ((verified_at IS NULL) = (hold_expires_at IS NULL))
);

-- The attempts for one address, which leaving the site deletes.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX login_attempts_address_idx ON login_attempts (address);

-- What the caps on sending count (ADR 0015): one row per Login code sent, kept for 24 hours.
-- Its own table because an attempt is replaced or deleted while its send must still count.
-- `client` is the client as the API groups it (an IPv4 address or an IPv6 /64), as text.
CREATE TABLE sent_login_codes (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    address text NOT NULL,
    client text NOT NULL,
    sent_at timestamptz NOT NULL
);

-- One index per cap: per address, per client and, with the hourly cleanup, across the site.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX sent_login_codes_address_sent_at_idx ON sent_login_codes (address, sent_at);
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX sent_login_codes_client_sent_at_idx ON sent_login_codes (client, sent_at);
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX sent_login_codes_sent_at_idx ON sent_login_codes (sent_at);

-- The Usernames of Members who left, which nobody may take again (ADR 0017). The folded form
-- only: no id, no date and no link to the person, so add no column here.
CREATE TABLE retired_usernames (
    username_folded text PRIMARY KEY
);

-- The record that a Member left (ADR 0017). `member_id` references nothing, since the Member is
-- gone; the hourly cleanup clears it after 8 days and deletes the row after 5 years.
CREATE TABLE departures (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    member_id uuid,
    departed_at timestamptz NOT NULL
);
