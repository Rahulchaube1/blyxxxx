-- Install in the website's private PostgreSQL database before enabling joins.
-- Only server-keyed digests are sent to this function, never form fields or IPs.
CREATE SCHEMA IF NOT EXISTS blyx_bdg;
CREATE TABLE IF NOT EXISTS blyx_bdg.join_limits (
    network_key text PRIMARY KEY CHECK (network_key ~ '^[0-9a-f]{64}$'),
    request_key text NOT NULL CHECK (request_key ~ '^[0-9a-f]{64}$'),
    last_sent timestamptz NOT NULL,
    attempts smallint NOT NULL CHECK (attempts BETWEEN 1 AND 40)
);
CREATE INDEX IF NOT EXISTS join_limits_last_sent ON blyx_bdg.join_limits (last_sent);

CREATE OR REPLACE FUNCTION blyx_bdg.reserve_join(network_id text, request_id text)
RETURNS text LANGUAGE plpgsql AS $$
DECLARE
    at_time timestamptz := statement_timestamp();
    today date := (at_time AT TIME ZONE 'UTC')::date;
    previous blyx_bdg.join_limits%ROWTYPE;
BEGIN
    DELETE FROM blyx_bdg.join_limits WHERE last_sent < at_time - interval '24 hours';

    -- Concurrent first requests must compete for the same row before counting.
    INSERT INTO blyx_bdg.join_limits (network_key, request_key, last_sent, attempts)
        VALUES (network_id, request_id, at_time, 1)
        ON CONFLICT (network_key) DO NOTHING;
    IF FOUND THEN RETURN 'ok'; END IF;

    SELECT * INTO STRICT previous FROM blyx_bdg.join_limits WHERE network_key = network_id FOR UPDATE;
    -- An interrupted browser handoff can retry without using another slot.
    IF previous.request_key = request_id AND previous.last_sent > at_time - interval '5 minutes' THEN
        RETURN 'ok';
    END IF;
    IF previous.last_sent > at_time - interval '15 seconds' THEN RETURN 'wait'; END IF;
    IF (previous.last_sent AT TIME ZONE 'UTC')::date <> today THEN previous.attempts := 0; END IF;
    IF previous.attempts >= 40 THEN RETURN 'daily'; END IF;

    UPDATE blyx_bdg.join_limits
    SET last_sent = at_time, request_key = request_id, attempts = previous.attempts + 1
    WHERE network_key = network_id;
    RETURN 'ok';
END;
$$;
REVOKE ALL ON SCHEMA blyx_bdg FROM PUBLIC;
REVOKE ALL ON TABLE blyx_bdg.join_limits FROM PUBLIC;
REVOKE ALL ON FUNCTION blyx_bdg.reserve_join(text, text) FROM PUBLIC;
