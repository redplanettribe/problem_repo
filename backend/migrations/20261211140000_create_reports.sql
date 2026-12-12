-- A Report: a message from anyone, Member or not, telling the Operator that a Problem should not
-- be on the site (GLOSSARY.md, spec #202). A new table no deployed code reads, so it needs no
-- expand/contract split (ADR 0007).
--
-- It holds what the person typed, the client it came from and when it arrived, and no Member id,
-- even when they were logged in: leaving the site has nothing here to erase. There is no
-- "handled" state; what was done lives in the reason given to a hide or a block.
-- `reason` is one of the four the form offers, by the names the domain crate gives them.
-- `text` is trimmed and at most 1,000 characters, and `reply_address` is an email address
-- trimmed and lowercased, or null; those rules live in the domain crate's Report entity.
-- `client` is the client as the API groups it (an IPv4 address or an IPv6 /64, ADR 0015), as
-- text; the hourly cleanup clears it 24 hours after `received_at`, so it is nullable.
-- `received_at` has no default: the API passes in every time.
-- No timeouts needed: the reference to `problems` holds its lock only while this empty table is
-- created, and production's `problems` is empty.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE TABLE reports (
    id uuid PRIMARY KEY DEFAULT uuidv7(),
    problem_id uuid NOT NULL CONSTRAINT reports_problem_id_fkey REFERENCES problems (id),
    reason text NOT NULL CONSTRAINT reports_reason_is_known
        CHECK (reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    text text NOT NULL,
    reply_address text,
    client text,
    received_at timestamptz NOT NULL
);

-- Whether a client reported a Problem in the last 24 hours, which is answered as a success and
-- not stored twice. It also serves the reference to `problems`.
-- squawk-ignore require-lock-timeout, require-statement-timeout
CREATE INDEX reports_problem_id_client_received_at_idx
    ON reports (problem_id, client, received_at);
