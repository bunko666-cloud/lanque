<p align="center">
  <img src="assets/lanque-logo.png" alt="lanque logo" width="180" />
</p>

<h1 align="center">lanque（台灣藍鵲）</h1>

<p align="center">
  <strong>PostgreSQL Business Calendar, SLA Working-Time &amp; <code>tstzrange[]</code> Set-Algebra Extension in Rust (pgrx)</strong>
</p>

<p align="center">
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="https://bunko666-cloud.github.io/projects/">Projects Hub</a> ·
  <a href="LICENSE">Apache-2.0</a>
</p>

---

**`lanque`** (*Urocissa caerulea*, Taiwan Blue Magpie) is a zero-SPI, `IMMUTABLE PARALLEL SAFE` PostgreSQL 19 extension written in Rust (`pgrx 0.19.5`). It replaces fragile `generate_series` calendar loops and nested `tstzmultirange` subqueries with 18 pure-Rust functions for **business calendars** (including built-in Taiwan 2024–2027 national holidays and Saturday makeup workdays), **SLA working-time arithmetic** (with configurable business hours, lunch breaks, and IANA timezones), and **`tstzrange[]` sweep-line set algebra**.

## Features (18 `IMMUTABLE PARALLEL SAFE` Functions)

### 1. Business Calendar (8 functions)
| Function | Description |
|---|---|
| `lanque_tw_holidays(year)` | Built-in Taiwan national holidays (`date[]`) for 2024–2027 |
| `lanque_tw_makeup_days(year)` | Built-in Taiwan Saturday makeup workdays (`date[]`) for 2024–2027 |
| `lanque_is_business_day(d, holidays, makeup_days)` | Whether `d` is a business day (Mon–Fri minus holidays, plus makeup days) |
| `lanque_add_business_days(d, n, holidays, makeup_days)` | Add or subtract `n` business days (`O(1)` fast path + holiday adjustment) |
| `lanque_business_days_between(d1, d2, holidays, makeup_days)` | Signed count of business days in `(d1, d2]` (or `-[d2, d1)`) |
| `lanque_next_business_day(d, holidays, makeup_days)` | First business day on or after `d` |
| `lanque_month_end_business_day(year, month, holidays, makeup_days)` | Last business day of a given `(year, month)` |
| `lanque_business_days_series(d1, d2, holidays, makeup_days)` | Set-returning list of business days in `[d1, d2]` |

### 2. SLA Working-Time Arithmetic (4 functions)
| Function | Description |
|---|---|
| `lanque_sla_minutes(start_ts, end_ts, work_start, work_end, lunch_start, lunch_end, holidays, makeup_days, tz)` | Exact working minutes between two `timestamptz` values (supports optional lunch break and any IANA timezone; `O(1)` fixed-offset fast path for `Asia/Taipei`, `UTC`, `Asia/Tokyo`, etc.) |
| `lanque_sla_add_minutes(start_ts, minutes, work_start, work_end, lunch_start, lunch_end, holidays, makeup_days, tz)` | Compute exact SLA deadline timestamp after adding `minutes` of working time |
| `lanque_is_working_time(ts, work_start, work_end, lunch_start, lunch_end, holidays, makeup_days, tz)` | Whether `ts` falls inside active working hours (excluding holidays & lunch break) |
| `lanque_sla_breach_minutes(start_ts, end_ts, sla_limit_minutes, ...)` | Overdue minutes beyond `sla_limit_minutes` (`0.0` when within SLA) |

### 3. `tstzrange[]` Sweep-Line Set Algebra (5 functions)
| Function | Description |
|---|---|
| `lanque_range_merge(ranges)` | Merge overlapping/adjacent `tstzrange[]` into sorted disjoint `[lower, upper)` spans |
| `lanque_range_subtract(base_ranges, sub_ranges)` | Set difference `A \ B` in `O((n + m) log(n + m))` |
| `lanque_range_gaps(ranges, bound_start, bound_end)` | Uncovered gaps inside `[bound_start, bound_end)` |
| `lanque_range_total_seconds(ranges)` | Exact union duration in seconds (deduplicating overlaps) |
| `lanque_range_overlap_seconds(a, b)` | Exact intersection duration in seconds between two `tstzrange[]` sets |

## Verification & Single-Core Benchmark

Tested on Rocky Linux 10.3 (`x86_64`), PostgreSQL 19.0, Rust `1.100.1`, `pgrx 0.19.5`, `max_parallel_workers_per_gather = 0`, 5-run median, with exact checksum verification against Pure SQL:

- **Oracle Verification**: **356 / 356 checks passed**, 0 failures, `max_abs_err = 0.000e+00` against an independent Python `zoneinfo` + minute-level / sweep-line oracle.

| Case | `lanque` (ms) | Pure SQL (ms) | Speedup | Checksum |
|---|---:|---:|---:|:---:|
| Q1 Business Days Between (50k distinct pairs, TW holidays + makeup) | **18.90** | 873.32 | **46.22×** | EXACT |
| Q2 SLA Working Minutes w/ Lunch + TW Holidays (50k unique tickets) | **21.58** | 211.24 | **9.79×** | EXACT |
| Q3 Range Merge + Total Seconds (20k rows × 12 spans) | **22.20** | 22.90 | **1.03×** | EXACT |
| Q4 Two-Set Range Overlap Seconds (20k rows × 12×12 spans) | **39.45** | 57.89 | **1.47×** | EXACT |

## Quick Start

```sql
CREATE EXTENSION lanque;

-- 1) Taiwan 2025 Lunar New Year & Feb 8 Saturday makeup workday
SELECT lanque_is_business_day('2025-01-29', lanque_tw_holidays(2025), lanque_tw_makeup_days(2025)); -- false
SELECT lanque_is_business_day('2025-02-08', lanque_tw_holidays(2025), lanque_tw_makeup_days(2025)); -- true

-- 2) Exact SLA working minutes across lunch break and weekend
SELECT lanque_sla_minutes(
    '2025-03-07 11:30:00+08',
    '2025-03-10 10:15:00+08',
    '09:00', '18:00', '12:00', '13:00',
    lanque_tw_holidays(2025), lanque_tw_makeup_days(2025),
    'Asia/Taipei'
); -- 405.0 minutes

-- 3) SLA deadline +240 working minutes from Friday 16:30
SELECT lanque_sla_add_minutes(
    '2025-03-07 16:30:00+08', 240,
    '09:00', '18:00', '12:00', '13:00',
    lanque_tw_holidays(2025), lanque_tw_makeup_days(2025),
    'Asia/Taipei'
); -- 2025-03-10 11:30:00+08

-- 4) Find uncovered maintenance gaps in a 24h window
SELECT lanque_range_gaps(
    ARRAY['[2025-03-01 02:00+08, 2025-03-01 05:00+08)'::tstzrange,
          '[2025-03-01 04:00+08, 2025-03-01 08:00+08)'::tstzrange],
    '2025-03-01 00:00+08', '2025-03-01 12:00+08'
);
```

## Changes in 0.1.1: infinite date / timestamp inputs

Since 0.1.1, scalar `date` / `timestamptz` arguments of `infinity` or `-infinity` raise an error
(SQLSTATE `22008`, e.g. `lanque_next_business_day: infinite date is not supported (argument "d")`).
The same applies to infinite dates inside `holidays` / `makeup_days` arrays. In 0.1.0 such inputs were
treated as ordinary internal integers and could return overflowed or meaningless results, and
`lanque_business_days_series(..., 'infinity')` could exhaust memory.

Why an error: an infinite calendar date has no weekday and no business-day count, so any numeric answer
would be arbitrary. PostgreSQL itself treats infinities as special values (e.g. `isfinite()`), and an
explicit error is safer than a silently wrong result.

Unbounded bounds in `tstzrange` arguments of the range functions remain supported, because there an
infinite bound means "no bound".

Upgrade from 0.1.0: `ALTER EXTENSION lanque UPDATE TO '0.1.1';`. See [CHANGELOG.md](CHANGELOG.md).

## Changes in 0.1.2: NULL argument errors

Since 0.1.2, a NULL argument that is not allowed raises SQLSTATE `22004` (`null_value_not_allowed`) with the message
`<function_name>: argument "<param>" must not be NULL`, for example:

```sql
SELECT lanque_is_business_day(NULL);
-- ERROR:  lanque_is_business_day: argument "d" must not be NULL
```

Before 0.1.2 the error was `XX000: argument N must not be null`. NULL `holidays` / `makeup_days` are still treated
as empty arrays, and STRICT functions (`lanque_tw_holidays`, `lanque_tw_makeup_days`, the range functions) still
return NULL. The portable edition `lanque_portable` 0.1.2 reports the same SQLSTATE and message.

Upgrade from 0.1.1: `ALTER EXTENSION lanque UPDATE TO '0.1.2';`. See [CHANGELOG.md](CHANGELOG.md).

## Build & Install (PostgreSQL 19)

```bash
cargo install cargo-pgrx --version 0.19.5 --locked
cargo pgrx package --pg-config /usr/pgsql-19/bin/pg_config
```

## Contributors

See [CONTRIBUTORS.md](CONTRIBUTORS.md).

## License

Apache License 2.0 — see [LICENSE](LICENSE).


## 0.2.0: RFC 5545 RRULE date expansion

`lanque_rrule_expand(dtstart date, rrule text, window_end date DEFAULT NULL, max_results integer DEFAULT 1000) -> date[]`

Expands a calendar-date recurrence rule. Supported parts: `FREQ` (`DAILY`, `WEEKLY`, `MONTHLY`, `YEARLY`), `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY`, `BYMONTHDAY`, `BYMONTH`, `WKST`. A leading `RRULE:` is accepted.

If the rule has neither `COUNT` nor `UNTIL`, `window_end` is required, so an unbounded rule cannot enumerate forever. `max_results` is between 1 and 10000.

```sql
SELECT lanque_rrule_expand(DATE '2026-01-05', 'FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4');
-- {2026-01-05,2026-01-07,2026-01-12,2026-01-14}

SELECT lanque_rrule_expand(DATE '2026-01-31', 'FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3');
-- {2026-01-31,2026-02-28,2026-03-31}
```

Invalid rules raise SQLSTATE `22023`. A NULL `dtstart` or `rrule` raises SQLSTATE `22004`. The function is `IMMUTABLE PARALLEL SAFE`; it is not `STRICT`, because a NULL `window_end` means "no window".

Upgrade from 0.1.2: install the 0.2.0 library, then `ALTER EXTENSION lanque UPDATE TO '0.2.0';`.
