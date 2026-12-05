-- Run once against the website's private activity database.
CREATE SCHEMA IF NOT EXISTS blyx_usage;

CREATE TABLE IF NOT EXISTS blyx_usage.daily_browser (
    utc_day date NOT NULL,
    bucket smallint NOT NULL CHECK (bucket BETWEEN 0 AND 16383),
    last_seen timestamptz NOT NULL,
    last_sequence integer NOT NULL CHECK (last_sequence > 0),
    reported bit(255) NOT NULL,
    edited bit(255) NOT NULL,
    country text NOT NULL,
    referral text NOT NULL,
    PRIMARY KEY (utc_day, bucket)
);

CREATE OR REPLACE FUNCTION blyx_usage.record_run(
    for_day date, slot integer, seq integer, region text, source text, run_kind text
) RETURNS void LANGUAGE sql AS $$
    DELETE FROM blyx_usage.daily_browser WHERE utc_day < for_day - 6;

    -- One bit per reported run keeps retries and out-of-order reports idempotent.
    -- Higher sequence numbers can refresh presence after the daily stats cap.
    WITH report AS (
        SELECT CASE WHEN seq <= 255 THEN set_bit(0::bit(255), seq - 1, 1)
                    ELSE 0::bit(255) END AS mask
    )
    INSERT INTO blyx_usage.daily_browser AS existing
        (utc_day, bucket, last_seen, last_sequence, reported, edited, country, referral)
    SELECT for_day, slot, statement_timestamp(), seq, mask,
           CASE WHEN run_kind = 'edited' THEN mask ELSE 0::bit(255) END, region, source
    FROM report
    ON CONFLICT (utc_day, bucket) DO UPDATE SET
        last_seen = greatest(existing.last_seen, excluded.last_seen),
        last_sequence = greatest(existing.last_sequence, excluded.last_sequence),
        reported = existing.reported | excluded.reported,
        edited = existing.edited | (excluded.edited & ~existing.reported)
    WHERE excluded.last_sequence > existing.last_sequence
       OR (excluded.reported & ~existing.reported) <> 0::bit(255);
$$;

CREATE OR REPLACE FUNCTION blyx_usage.summary() RETURNS jsonb LANGUAGE sql STABLE AS $$
    WITH week AS (
        SELECT * FROM blyx_usage.daily_browser
        WHERE utc_day BETWEEN (statement_timestamp() AT TIME ZONE 'UTC')::date - 6
                          AND (statement_timestamp() AT TIME ZONE 'UTC')::date
    ), totals AS (
        SELECT count(DISTINCT bucket) FILTER (
                   WHERE last_seen > statement_timestamp() - interval '15 minutes'
                     AND last_seen <= statement_timestamp()
               ) AS active,
               count(DISTINCT bucket) AS browsers,
               coalesce(sum(bit_count(reported)), 0) AS runs,
               coalesce(sum(bit_count(edited)), 0) AS edits,
               count(*) FILTER (WHERE referral = 'LinkedIn') AS linkedin
        FROM week
    ), regions AS (
        SELECT country, count(*) AS n FROM week GROUP BY country HAVING count(*) >= 5
    )
    SELECT jsonb_build_object(
        'active', active, 'observed', statement_timestamp(), 'browsers', browsers, 'runs', runs,
        'examples', jsonb_build_object('edited', edits, 'example', runs - edits),
        'countries', coalesce((SELECT jsonb_agg(jsonb_build_array(country, n) ORDER BY n DESC, country)
                               FROM regions), '[]'::jsonb),
        'linkedin', CASE WHEN linkedin >= 5 THEN linkedin END
    ) FROM totals;
$$;
