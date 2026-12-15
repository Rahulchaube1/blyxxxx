-- Run in an empty test database after bdg-join.sql.
BEGIN;
DO $$
DECLARE
    k text := repeat('a', 64);
    r text := repeat('b', 64);
    other text := repeat('c', 64);
BEGIN
    IF EXISTS (SELECT FROM blyx_bdg.join_limits) THEN RAISE EXCEPTION 'Use an empty test database'; END IF;
    ASSERT blyx_bdg.reserve_join(k, r) = 'ok';
    ASSERT blyx_bdg.reserve_join(k, r) = 'ok';
    ASSERT blyx_bdg.reserve_join(k, other) = 'wait';
    ASSERT (SELECT attempts FROM blyx_bdg.join_limits WHERE network_key = k) = 1;
    ASSERT blyx_bdg.reserve_join(other, r) = 'ok';
    UPDATE blyx_bdg.join_limits SET last_sent = statement_timestamp() - interval '15 seconds' WHERE network_key = k;
    ASSERT blyx_bdg.reserve_join(k, other) = 'ok';
    ASSERT (SELECT request_key FROM blyx_bdg.join_limits WHERE network_key = k) = other;

    -- Entries over 24 hours old are purged even for other networks.
    UPDATE blyx_bdg.join_limits SET last_sent = statement_timestamp() - interval '25 hours', attempts = 40;
    ASSERT blyx_bdg.reserve_join(k, r) = 'ok';
    ASSERT (SELECT count(*) FROM blyx_bdg.join_limits) = 1;
    ASSERT (SELECT attempts FROM blyx_bdg.join_limits WHERE network_key = k) = 1;

    IF (statement_timestamp() AT TIME ZONE 'UTC')::time >= time '00:06:00' THEN
        UPDATE blyx_bdg.join_limits SET last_sent = statement_timestamp() - interval '6 minutes', attempts = 39;
        ASSERT blyx_bdg.reserve_join(k, r) = 'ok';
        ASSERT (SELECT attempts FROM blyx_bdg.join_limits WHERE network_key = k) = 40;
        ASSERT blyx_bdg.reserve_join(k, r) = 'ok';
        UPDATE blyx_bdg.join_limits SET last_sent = statement_timestamp() - interval '20 seconds';
        ASSERT blyx_bdg.reserve_join(k, other) = 'daily';
    END IF;

    BEGIN
        PERFORM blyx_bdg.reserve_join('plain text', r);
        RAISE EXCEPTION 'Plain network identifier accepted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
END;
$$;
ROLLBACK;
