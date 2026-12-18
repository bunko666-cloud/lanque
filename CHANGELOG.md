# Changelog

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
