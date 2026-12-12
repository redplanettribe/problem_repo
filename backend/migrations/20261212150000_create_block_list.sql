-- The block list: what outlives a Member who leaves the site while Blocked (ADR 0020, which
-- amends ADR 0017), so that leaving is not a way around a block. A new table no deployed code
-- reads, so it needs no expand/contract split (ADR 0007).
--
-- One row per Blocked Login of someone who left: `login_hash` is the HMAC-SHA-256, under the
-- secret BLOCK_LIST_KEY, of the Login's issuer and subject, computed by the API, so the list
-- holds no email address and an address cannot be guessed and checked against it without the
-- key. `blocked_reason` is one of the four reasons of a Report by the names the domain crate
-- gives them, and `blocked_until` the block's review date, as on `logins`. Nothing else: no
-- Member id, no Username and no date of leaving, so add no column here.
--
-- Becoming a Member through a listed Login deletes its row, and the hourly cleanup deletes one
-- whose date has passed. Few rows, so the cleanup's scan of `blocked_until` needs no index.
CREATE TABLE block_list (
    login_hash bytea PRIMARY KEY
        CONSTRAINT block_list_login_hash_is_sha256 CHECK (octet_length(login_hash) = 32),
    blocked_reason text NOT NULL CONSTRAINT block_list_blocked_reason_is_known
        CHECK (blocked_reason IN ('personal-data', 'spam', 'offensive-or-illegal', 'other')),
    blocked_until timestamptz NOT NULL
);
