-- lanque 0.1.2 regression: NULL arguments that are not allowed raise SQLSTATE 22004
-- with the message  <function_name>: argument "<param>" must not be NULL.
-- STRICT functions (lanque_tw_holidays, lanque_tw_makeup_days, the range functions) still return NULL.
-- Run with ON_ERROR_STOP off. The expected SQLSTATE and message are shown in the comment above each statement.
SET statement_timeout = '10s';
SET temp_file_limit = '1GB';
\set VERBOSITY verbose

-- expects ERROR:  22004: lanque_is_business_day: argument "d" must not be NULL
SELECT lanque_is_business_day(NULL);
-- expects ERROR:  22004: lanque_is_business_day: argument "d" must not be NULL
SELECT lanque_is_business_day(NULL, NULL, NULL);
-- expects true
SELECT lanque_is_business_day('2026-02-13', NULL, NULL);
-- expects ERROR:  22004: lanque_add_business_days: argument "d" must not be NULL
SELECT lanque_add_business_days(NULL, 1);
-- expects ERROR:  22004: lanque_add_business_days: argument "n" must not be NULL
SELECT lanque_add_business_days('2026-02-13', NULL);
-- expects ERROR:  22004: lanque_add_business_days: argument "d" must not be NULL
SELECT lanque_add_business_days(NULL, NULL);
-- expects ERROR:  22004: lanque_business_days_between: argument "start_d" must not be NULL
SELECT lanque_business_days_between(NULL, '2026-02-20');
-- expects ERROR:  22004: lanque_business_days_between: argument "end_d" must not be NULL
SELECT lanque_business_days_between('2026-02-13', NULL);
-- expects ERROR:  22004: lanque_business_days_between: argument "start_d" must not be NULL
SELECT lanque_business_days_between(NULL, NULL);
-- expects ERROR:  22004: lanque_next_business_day: argument "d" must not be NULL
SELECT lanque_next_business_day(NULL);
-- expects ERROR:  22004: lanque_month_end_business_day: argument "year" must not be NULL
SELECT lanque_month_end_business_day(NULL, 2);
-- expects ERROR:  22004: lanque_month_end_business_day: argument "month" must not be NULL
SELECT lanque_month_end_business_day(2026, NULL);
-- expects ERROR:  22004: lanque_month_end_business_day: argument "year" must not be NULL
SELECT lanque_month_end_business_day(NULL, NULL);
-- expects ERROR:  22004: lanque_business_days_series: argument "start_d" must not be NULL
SELECT array_agg(x) FROM lanque_business_days_series(NULL, '2026-02-20') x;
-- expects ERROR:  22004: lanque_business_days_series: argument "end_d" must not be NULL
SELECT array_agg(x) FROM lanque_business_days_series('2026-02-13', NULL) x;
-- expects NULL
SELECT lanque_tw_holidays(NULL);
-- expects NULL
SELECT lanque_tw_makeup_days(NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "start_ts" must not be NULL
SELECT lanque_sla_minutes(NULL, '2026-02-17 10:00+08');
-- expects ERROR:  22004: lanque_sla_minutes: argument "end_ts" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "work_start" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', work_start => NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "work_end" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', work_end => NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "lunch_start" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', lunch_start => NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "lunch_end" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', lunch_end => NULL);
-- expects 960
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', holidays => NULL);
-- expects 960
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', makeup_days => NULL);
-- expects ERROR:  22004: lanque_sla_minutes: argument "tz_name" must not be NULL
SELECT lanque_sla_minutes('2026-02-13 10:00+08', '2026-02-17 10:00+08', tz_name => NULL);
-- expects ERROR:  22004: lanque_sla_add_minutes: argument "start_ts" must not be NULL
SELECT lanque_sla_add_minutes(NULL, 10);
-- expects ERROR:  22004: lanque_sla_add_minutes: argument "add_minutes" must not be NULL
SELECT lanque_sla_add_minutes('2026-02-13 10:00+08', NULL);
-- expects ERROR:  22004: lanque_sla_add_minutes: argument "work_start" must not be NULL
SELECT lanque_sla_add_minutes('2026-02-13 10:00+08', 10, work_start => NULL);
-- expects ERROR:  22004: lanque_sla_add_minutes: argument "lunch_end" must not be NULL
SELECT lanque_sla_add_minutes('2026-02-13 10:00+08', 10, lunch_end => NULL);
-- expects ERROR:  22004: lanque_sla_add_minutes: argument "tz_name" must not be NULL
SELECT lanque_sla_add_minutes('2026-02-13 10:00+08', 10, tz_name => NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "ts" must not be NULL
SELECT lanque_is_working_time(NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "work_start" must not be NULL
SELECT lanque_is_working_time('2026-02-13 10:00+08', work_start => NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "work_end" must not be NULL
SELECT lanque_is_working_time('2026-02-13 10:00+08', work_end => NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "lunch_start" must not be NULL
SELECT lanque_is_working_time('2026-02-13 10:00+08', lunch_start => NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "lunch_end" must not be NULL
SELECT lanque_is_working_time('2026-02-13 10:00+08', lunch_end => NULL);
-- expects ERROR:  22004: lanque_is_working_time: argument "tz_name" must not be NULL
SELECT lanque_is_working_time('2026-02-13 10:00+08', tz_name => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "start_ts" must not be NULL
SELECT lanque_sla_breach_minutes(NULL, '2026-02-13 17:00+08', 60);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "end_ts" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', NULL, 60);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "target_minutes" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "work_start" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', 60, work_start => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "work_end" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', 60, work_end => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "lunch_start" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', 60, lunch_start => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "lunch_end" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', 60, lunch_end => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "tz_name" must not be NULL
SELECT lanque_sla_breach_minutes('2026-02-13 10:00+08', '2026-02-13 17:00+08', 60, tz_name => NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "start_ts" must not be NULL
SELECT lanque_sla_breach_minutes(NULL, '2026-02-13 17:00+08', NULL);
-- expects ERROR:  22004: lanque_sla_breach_minutes: argument "start_ts" must not be NULL
SELECT lanque_sla_breach_minutes(NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);
-- expects NULL
SELECT lanque_range_merge(NULL);
-- expects NULL
SELECT lanque_range_subtract(NULL, '{}');
-- expects NULL
SELECT lanque_range_gaps(NULL, NULL);
-- expects NULL
SELECT lanque_range_total_seconds(NULL);
-- expects NULL
SELECT lanque_range_overlap_seconds(NULL, NULL);
-- expects ERROR:  22004: lanque_business_days_between: argument "start_d" must not be NULL
SELECT lanque_business_days_between(NULL, 'infinity');
-- expects ERROR:  22008: lanque_is_business_day: infinite date is not supported (argument "d")
SELECT lanque_is_business_day('infinity', ARRAY['infinity']::date[]);
-- expects ERROR:  22004: lanque_sla_minutes: argument "end_ts" must not be NULL
SELECT lanque_sla_minutes('infinity', NULL);
-- expects ERROR:  22004: lanque_is_business_day: argument "d" must not be NULL
SELECT lanque_is_business_day(NULL, ARRAY['infinity']::date[]);
