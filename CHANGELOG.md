# Changelog

## 0.1.2 — 2026-12-18

### Changed
- NULL arguments that are not allowed now raise SQLSTATE `22004` (`null_value_not_allowed`) with the message
  `<function_name>: argument "<param>" must not be NULL`, e.g. `lanque_is_business_day: argument "d" must not be NULL`.
  Before 0.1.2 these non-STRICT functions raised SQLSTATE `XX000` with the message `argument N must not be null`.
- Affected: `lanque_is_business_day` (`d`), `lanque_add_business_days` (`d`, `n`),
  `lanque_business_days_between` (`start_d`, `end_d`), `lanque_next_business_day` (`d`),
  `lanque_month_end_business_day` (`year`, `month`), `lanque_business_days_series` (`start_d`, `end_d`),
  and the SLA functions `lanque_sla_minutes`, `lanque_sla_add_minutes`, `lanque_is_working_time`,
  `lanque_sla_breach_minutes` (their timestamp, minute, working-hour and `tz_name` arguments).
- Unchanged: NULL `holidays` / `makeup_days` are still treated as empty arrays, and the STRICT functions
  (`lanque_tw_holidays`, `lanque_tw_makeup_days` and the five range functions) still return NULL for a NULL argument.
- The NULL checks run in argument order and before the +/-infinity checks, as before.
- The portable edition `lanque_portable` 0.1.2 uses the same SQLSTATE and messages.

### Upgrade
- `ALTER EXTENSION lanque UPDATE TO '0.1.2';` (no SQL objects change; install the 0.1.2 library first).
- Regression cases: [`examples/regression_null_arguments.sql`](examples/regression_null_arguments.sql).

## 0.1.1 — 2026-12-18

### Changed
- Scalar `date` / `timestamptz` arguments equal to `infinity` or `-infinity` are now rejected with
  SQLSTATE `22008` and a message such as `lanque_next_business_day: infinite date is not supported (argument "d")`.
  This applies to `lanque_is_business_day`, `lanque_add_business_days`, `lanque_business_days_between`,
  `lanque_next_business_day`, `lanque_business_days_series`, `lanque_sla_minutes`, `lanque_sla_add_minutes`,
  `lanque_is_working_time` and `lanque_sla_breach_minutes`, and to infinite dates inside the `holidays` /
  `makeup_days` arrays of every function that accepts them (including `lanque_month_end_business_day`).
- In 0.1.0 infinite values were handled as ordinary internal integers (`i32::MIN/MAX`, `i64::MIN/MAX`),
  which produced overflowed, wrapped or meaningless results, and `lanque_business_days_series` with an
  `infinity` upper bound tried to enumerate billions of days.
- Unbounded bounds of `tstzrange` arguments to the five range functions (`lanque_range_merge`,
  `lanque_range_subtract`, `lanque_range_gaps`, `lanque_range_total_seconds`, `lanque_range_overlap_seconds`)
  are still supported: there an infinite bound means "no bound" and the algebra is well defined.
- The portable edition `lanque_portable` 0.1.1 implements the same rule with the same SQLSTATE and messages.

### Upgrade
- `ALTER EXTENSION lanque UPDATE TO '0.1.1';` (no SQL objects change; install the 0.1.1 library first).
- Regression cases: [`examples/regression_infinite_inputs.sql`](examples/regression_infinite_inputs.sql).

## 0.1.0
- Initial release.

## 0.2.0 — 2026-12-22

### Added
- `lanque_rrule_expand(dtstart date, rrule text, window_end date DEFAULT NULL, max_results integer DEFAULT 1000)` expands an RFC 5545 RRULE on calendar dates.
- Supported parts: `FREQ` (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`), `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY`, `BYMONTHDAY`, `BYMONTH`, `WKST`.
- A rule with neither `COUNT` nor `UNTIL` requires `window_end`.
- Invalid rules raise SQLSTATE `22023`. NULL `dtstart` or `rrule` raises SQLSTATE `22004`.

### Upgrade
- Install the 0.2.0 library, then `ALTER EXTENSION lanque UPDATE TO '0.2.0';`.
- Upgrade script: [`lanque--0.1.2--0.2.0.sql`](lanque--0.1.2--0.2.0.sql).
