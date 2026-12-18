-- lanque 0.1.1 regression: +/-infinity scalar date / timestamptz inputs are rejected (SQLSTATE 22008).
-- Run with ON_ERROR_STOP off; every call below that passes infinity must raise
--   ERROR:  lanque_<fn>: infinite date|timestamp is not supported (argument "...")
SET statement_timeout = '10s';
SET temp_file_limit = '1GB';
\set VERBOSITY verbose

SELECT lanque_is_business_day('infinity');
SELECT lanque_is_business_day('-infinity');
SELECT lanque_is_business_day('2026-01-05', ARRAY['infinity']::date[]);          -- infinite holiday
SELECT lanque_add_business_days('infinity', 0);
SELECT lanque_add_business_days('infinity', -1);
SELECT lanque_add_business_days('-infinity', 1);
SELECT lanque_add_business_days('-infinity', -1);
SELECT lanque_business_days_between('-infinity', '2026-01-01');
SELECT lanque_business_days_between('2026-01-01', 'infinity');
SELECT lanque_next_business_day('infinity');
SELECT lanque_next_business_day('-infinity');
SELECT lanque_month_end_business_day(2026, 1, ARRAY['-infinity']::date[]);
SELECT * FROM lanque_business_days_series('2026-01-01', 'infinity');          -- 0.1.0 could exhaust memory
SELECT * FROM lanque_business_days_series('-infinity', '2026-01-05');
SELECT lanque_sla_minutes('2026-01-05', 'infinity');
SELECT lanque_sla_minutes('-infinity', '2026-01-05');
SELECT lanque_sla_add_minutes('infinity', 60);
SELECT lanque_sla_add_minutes('-infinity', 60);
SELECT lanque_is_working_time('infinity');
SELECT lanque_sla_breach_minutes('2026-01-05', 'infinity', 60);

-- Unbounded tstzrange bounds are still supported ("infinite" there means "no bound"):
SELECT lanque_range_merge(ARRAY['(,2026-01-02)', '[2026-01-01,)']::tstzrange[]);   -- {"(,)"}
SELECT lanque_range_subtract('(,)', ARRAY['[2026-01-01,2026-01-02)']::tstzrange[]);
SELECT lanque_range_overlap_seconds(ARRAY['(,2026-01-02)']::tstzrange[], ARRAY['[2026-01-01,)']::tstzrange[]); -- 86400

-- Finite inputs are unchanged:
SELECT lanque_is_business_day('2026-01-05'), lanque_add_business_days('2026-01-05', 3);
