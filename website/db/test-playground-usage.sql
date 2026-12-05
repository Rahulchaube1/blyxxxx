-- Run in an empty test database after playground-usage.sql.
BEGIN;
DO $$
DECLARE
    today date := (statement_timestamp() AT TIME ZONE 'UTC')::date;
    sample jsonb;
BEGIN
    IF EXISTS (SELECT FROM blyx_usage.daily_browser) THEN
        RAISE EXCEPTION 'Use an empty test database';
    END IF;
    ASSERT (blyx_usage.summary()->>'active')::int = 0;

    PERFORM blyx_usage.record_run(today, 9, 2, 'IN', 'LinkedIn', 'edited');
    PERFORM blyx_usage.record_run(today, 9, 2, 'IN', 'LinkedIn', 'example');
    PERFORM blyx_usage.record_run(today, 9, 1, 'IN', 'LinkedIn', 'example');
    sample := blyx_usage.summary();
    ASSERT sample @> '{"active":1,"browsers":1,"runs":2,"examples":{"edited":1,"example":1},"countries":[],"linkedin":null}';

    FOR n IN 3..255 LOOP
        PERFORM blyx_usage.record_run(today, 9, n, 'IN', 'LinkedIn', 'example');
    END LOOP;
    UPDATE blyx_usage.daily_browser SET last_seen = statement_timestamp() - interval '15 minutes';
    PERFORM blyx_usage.record_run(today, 9, 255, 'IN', 'LinkedIn', 'example');
    ASSERT (blyx_usage.summary()->>'active')::int = 0, 'Expired runs and duplicate reports must not count as active';
    PERFORM blyx_usage.record_run(today, 9, 256, 'IN', 'LinkedIn', 'edited');
    ASSERT blyx_usage.summary() @> '{"active":1,"runs":255}', 'A successful run after the cap must refresh presence';

    PERFORM blyx_usage.record_run(today - 1, 9, 1, 'IN', 'LinkedIn', 'edited');
    ASSERT blyx_usage.summary() @> '{"active":1,"browsers":1,"runs":256}', 'Count the same slot once across dates';
    FOR slot IN 10..12 LOOP
        PERFORM blyx_usage.record_run(today, slot, 1, 'IN', 'LinkedIn', 'example');
    END LOOP;
    ASSERT blyx_usage.summary() @> '{"active":4,"countries":[["IN",5]],"linkedin":5}';

    PERFORM blyx_usage.record_run(today - 7, 20, 1, 'IN', 'LinkedIn', 'example');
    ASSERT (blyx_usage.summary()->>'browsers')::int = 4, 'Only seven UTC dates belong in the weekly count';
    PERFORM blyx_usage.record_run(today, 12, 2, 'IN', 'LinkedIn', 'example');
    ASSERT NOT EXISTS (SELECT FROM blyx_usage.daily_browser WHERE utc_day < today - 6);
END;
$$;
ROLLBACK;
