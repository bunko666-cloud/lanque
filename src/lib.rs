mod calendar;
mod ranges;

use pgrx::datum::{Array, Date, Range, RangeBound, Time, TimestampWithTimeZone};
use pgrx::prelude::*;

::pgrx::pg_module_magic!();

/// Zero-allocation stack buffer for small holiday/makeup date[] arrays (falls back to Vec if > 64).
enum DateBuf {
    Stack([i32; 64], usize),
    Heap(Vec<i32>),
}

impl DateBuf {
    #[inline]
    fn from_pg_array(arr: Option<Array<Date>>) -> Self {
        let Some(a) = arr else {
            return DateBuf::Stack([0; 64], 0);
        };
        let len = a.len();
        if len == 0 {
            return DateBuf::Stack([0; 64], 0);
        }
        if len <= 64 {
            let mut buf = [0i32; 64];
            let mut n = 0usize;
            for item in a.iter().flatten() {
                buf[n] = item.to_pg_epoch_days();
                n += 1;
            }
            DateBuf::Stack(buf, n)
        } else {
            let mut v = Vec::with_capacity(len);
            for item in a.iter().flatten() {
                v.push(item.to_pg_epoch_days());
            }
            DateBuf::Heap(v)
        }
    }

    #[inline]
    fn as_slice(&self) -> &[i32] {
        match self {
            DateBuf::Stack(b, n) => &b[..*n],
            DateBuf::Heap(v) => v.as_slice(),
        }
    }
}


/// 0.1.1: ±infinity scalar `date` / `timestamptz` inputs are rejected with a clear error.
/// In 0.1.0 they were treated as ordinary internal integers (i32::MIN/MAX, i64::MIN/MAX),
/// which produced overflowed, wrapped or meaningless results, and made
/// `lanque_business_days_series` enumerate billions of days when the upper bound was infinity.
/// Unbounded *range* bounds of tstzrange (range functions) remain supported: there
/// "infinite" means "no bound", which is well defined for range algebra.
#[inline]
fn reject_infinite_date(d: Option<Date>, fn_name: &str, arg: &str) {
    if let Some(d) = d {
        if !d.is_finite() {
            ereport!(
                PgLogLevel::ERROR,
                PgSqlErrorCode::ERRCODE_DATETIME_FIELD_OVERFLOW,
                format!("{fn_name}: infinite date is not supported (argument \"{arg}\")"),
                "Pass a finite date instead of 'infinity' or '-infinity'."
            );
        }
    }
}

#[inline]
fn reject_infinite_date_array(a: &Option<Array<Date>>, fn_name: &str, arg: &str) {
    if let Some(arr) = a {
        for item in arr.iter().flatten() {
            if !item.is_finite() {
                ereport!(
                    PgLogLevel::ERROR,
                    PgSqlErrorCode::ERRCODE_DATETIME_FIELD_OVERFLOW,
                    format!("{fn_name}: infinite date is not supported (argument \"{arg}\")"),
                    "Remove 'infinity' or '-infinity' from the holiday/makeup-day array."
                );
            }
        }
    }
}

#[inline]
fn reject_infinite_calendar_arrays(
    holidays: &Option<Array<Date>>,
    makeup_days: &Option<Array<Date>>,
    fn_name: &str,
) {
    reject_infinite_date_array(holidays, fn_name, "holidays");
    reject_infinite_date_array(makeup_days, fn_name, "makeup_days");
}

#[inline]
fn reject_infinite_tstz(ts: Option<TimestampWithTimeZone>, fn_name: &str, arg: &str) {
    if let Some(ts) = ts {
        if !ts.is_finite() {
            ereport!(
                PgLogLevel::ERROR,
                PgSqlErrorCode::ERRCODE_DATETIME_FIELD_OVERFLOW,
                format!("{fn_name}: infinite timestamp is not supported (argument \"{arg}\")"),
                "Pass a finite timestamp instead of 'infinity' or '-infinity'."
            );
        }
    }
}

#[inline]
fn pg_range_to_span(r: &Range<TimestampWithTimeZone>) -> Option<ranges::Span> {
    if r.is_empty() {
        return None;
    }
    let lo = match r.lower() {
        Some(RangeBound::Inclusive(ts)) => i64::from(*ts),
        Some(RangeBound::Exclusive(ts)) => i64::from(*ts).saturating_add(1),
        Some(RangeBound::Infinite) | None => i64::MIN,
    };
    let hi = match r.upper() {
        Some(RangeBound::Exclusive(ts)) => i64::from(*ts),
        Some(RangeBound::Inclusive(ts)) => i64::from(*ts).saturating_add(1),
        Some(RangeBound::Infinite) | None => i64::MAX,
    };
    let sp = ranges::Span { lo, hi };
    if sp.is_empty() { None } else { Some(sp) }
}

#[inline]
fn span_to_pg_range(s: ranges::Span) -> Range<TimestampWithTimeZone> {
    let lo = if s.lo == i64::MIN {
        RangeBound::Infinite
    } else {
        RangeBound::Inclusive(TimestampWithTimeZone::try_from(s.lo).expect("valid tstz"))
    };
    let hi = if s.hi == i64::MAX {
        RangeBound::Infinite
    } else {
        RangeBound::Exclusive(TimestampWithTimeZone::try_from(s.hi).expect("valid tstz"))
    };
    Range::new(lo, hi)
}

#[inline]
fn collect_spans(arr: Array<Range<TimestampWithTimeZone>>) -> Vec<ranges::Span> {
    let mut out = Vec::with_capacity(arr.len());
    for item in arr.iter().flatten() {
        if let Some(sp) = pg_range_to_span(&item) {
            out.push(sp);
        }
    }
    out
}

// =========================================================================
// 1. Business Calendar Functions (8 functions)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn lanque_is_business_day(
    d: Date,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> bool {
    reject_infinite_date(Some(d), "lanque_is_business_day", "d");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_is_business_day");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    calendar::is_business_day_pg(d.to_pg_epoch_days(), h.as_slice(), m.as_slice())
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_add_business_days(
    d: Date,
    n: i32,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> Date {
    reject_infinite_date(Some(d), "lanque_add_business_days", "d");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_add_business_days");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    let res = calendar::add_business_days_pg(d.to_pg_epoch_days(), n, h.as_slice(), m.as_slice());
    unsafe { Date::from_pg_epoch_days(res) }
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_business_days_between(
    start_d: Date,
    end_d: Date,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> i32 {
    reject_infinite_date(Some(start_d), "lanque_business_days_between", "start_d");
    reject_infinite_date(Some(end_d), "lanque_business_days_between", "end_d");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_business_days_between");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    calendar::business_days_between_pg(
        start_d.to_pg_epoch_days(),
        end_d.to_pg_epoch_days(),
        h.as_slice(),
        m.as_slice(),
    )
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_next_business_day(
    d: Date,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> Date {
    reject_infinite_date(Some(d), "lanque_next_business_day", "d");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_next_business_day");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    let res = calendar::next_business_day_pg(d.to_pg_epoch_days(), h.as_slice(), m.as_slice());
    unsafe { Date::from_pg_epoch_days(res) }
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_month_end_business_day(
    year: i32,
    month: i32,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> Date {
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_month_end_business_day");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    let res = calendar::month_end_business_day_pg(year, month as u32, h.as_slice(), m.as_slice())
        .unwrap_or_else(|e| error!("{}", e));
    unsafe { Date::from_pg_epoch_days(res) }
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_business_days_series(
    start_d: Date,
    end_d: Date,
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
) -> SetOfIterator<'static, Date> {
    reject_infinite_date(Some(start_d), "lanque_business_days_series", "start_d");
    reject_infinite_date(Some(end_d), "lanque_business_days_series", "end_d");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_business_days_series");
    let s = start_d.to_pg_epoch_days();
    let e = end_d.to_pg_epoch_days();
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    let mut out = Vec::new();
    let mut cur = s;
    while cur <= e {
        if calendar::is_business_day_pg(cur, h.as_slice(), m.as_slice()) {
            out.push(unsafe { Date::from_pg_epoch_days(cur) });
        }
        cur += 1;
    }
    SetOfIterator::new(out)
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_tw_holidays(year: i32) -> Vec<Date> {
    calendar::tw_holidays_for_year(year)
        .into_iter()
        .map(|d| unsafe { Date::from_pg_epoch_days(d) })
        .collect()
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_tw_makeup_days(year: i32) -> Vec<Date> {
    calendar::tw_makeups_for_year(year)
        .into_iter()
        .map(|d| unsafe { Date::from_pg_epoch_days(d) })
        .collect()
}

// =========================================================================
// 2. SLA Working-Time Functions (4 functions)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn lanque_sla_minutes(
    start_ts: TimestampWithTimeZone,
    end_ts: TimestampWithTimeZone,
    work_start: default!(Time, "'09:00:00'::time"),
    work_end: default!(Time, "'18:00:00'::time"),
    lunch_start: default!(Time, "'12:00:00'::time"),
    lunch_end: default!(Time, "'13:00:00'::time"),
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    tz_name: default!(&str, "'Asia/Taipei'"),
) -> f64 {
    reject_infinite_tstz(Some(start_ts), "lanque_sla_minutes", "start_ts");
    reject_infinite_tstz(Some(end_ts), "lanque_sla_minutes", "end_ts");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_sla_minutes");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    calendar::sla_minutes_fast(
        i64::from(start_ts),
        i64::from(end_ts),
        calendar::pg_time_to_micros(work_start),
        calendar::pg_time_to_micros(work_end),
        calendar::pg_time_to_micros(lunch_start),
        calendar::pg_time_to_micros(lunch_end),
        h.as_slice(),
        m.as_slice(),
        tz_name,
    )
    .unwrap_or_else(|e| error!("{}", e))
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_sla_add_minutes(
    start_ts: TimestampWithTimeZone,
    add_minutes: f64,
    work_start: default!(Time, "'09:00:00'::time"),
    work_end: default!(Time, "'18:00:00'::time"),
    lunch_start: default!(Time, "'12:00:00'::time"),
    lunch_end: default!(Time, "'13:00:00'::time"),
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    tz_name: default!(&str, "'Asia/Taipei'"),
) -> TimestampWithTimeZone {
    reject_infinite_tstz(Some(start_ts), "lanque_sla_add_minutes", "start_ts");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_sla_add_minutes");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    let pg_us = calendar::sla_add_minutes_fast(
        i64::from(start_ts),
        add_minutes,
        calendar::pg_time_to_micros(work_start),
        calendar::pg_time_to_micros(work_end),
        calendar::pg_time_to_micros(lunch_start),
        calendar::pg_time_to_micros(lunch_end),
        h.as_slice(),
        m.as_slice(),
        tz_name,
    )
    .unwrap_or_else(|e| error!("{}", e));
    TimestampWithTimeZone::try_from(pg_us).expect("valid tstz")
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_is_working_time(
    ts: TimestampWithTimeZone,
    work_start: default!(Time, "'09:00:00'::time"),
    work_end: default!(Time, "'18:00:00'::time"),
    lunch_start: default!(Time, "'12:00:00'::time"),
    lunch_end: default!(Time, "'13:00:00'::time"),
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    tz_name: default!(&str, "'Asia/Taipei'"),
) -> bool {
    reject_infinite_tstz(Some(ts), "lanque_is_working_time", "ts");
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_is_working_time");
    let h = DateBuf::from_pg_array(holidays);
    let m = DateBuf::from_pg_array(makeup_days);
    calendar::is_working_time_fast(
        i64::from(ts),
        calendar::pg_time_to_micros(work_start),
        calendar::pg_time_to_micros(work_end),
        calendar::pg_time_to_micros(lunch_start),
        calendar::pg_time_to_micros(lunch_end),
        h.as_slice(),
        m.as_slice(),
        tz_name,
    )
    .unwrap_or_else(|e| error!("{}", e))
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_sla_breach_minutes(
    start_ts: TimestampWithTimeZone,
    end_ts: TimestampWithTimeZone,
    target_minutes: f64,
    work_start: default!(Time, "'09:00:00'::time"),
    work_end: default!(Time, "'18:00:00'::time"),
    lunch_start: default!(Time, "'12:00:00'::time"),
    lunch_end: default!(Time, "'13:00:00'::time"),
    holidays: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    makeup_days: default!(Option<Array<Date>>, "ARRAY[]::date[]"),
    tz_name: default!(&str, "'Asia/Taipei'"),
) -> f64 {
    reject_infinite_calendar_arrays(&holidays, &makeup_days, "lanque_sla_breach_minutes");
    let used = lanque_sla_minutes(
        start_ts, end_ts, work_start, work_end, lunch_start, lunch_end,
        holidays, makeup_days, tz_name,
    );
    (used - target_minutes).max(0.0)
}

// =========================================================================
// 3. tstzrange Set Algebra Functions (5 functions)
// =========================================================================

#[pg_extern(immutable, parallel_safe)]
fn lanque_range_merge(
    ranges_in: Array<Range<TimestampWithTimeZone>>,
) -> Vec<Range<TimestampWithTimeZone>> {
    ranges::merge_spans(collect_spans(ranges_in))
        .into_iter()
        .map(span_to_pg_range)
        .collect()
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_range_subtract(
    base: Range<TimestampWithTimeZone>,
    cuts: Array<Range<TimestampWithTimeZone>>,
) -> Vec<Range<TimestampWithTimeZone>> {
    let Some(b) = pg_range_to_span(&base) else {
        return Vec::new();
    };
    ranges::subtract_spans(b, collect_spans(cuts))
        .into_iter()
        .map(span_to_pg_range)
        .collect()
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_range_gaps(
    ranges_in: Array<Range<TimestampWithTimeZone>>,
    bounds: Range<TimestampWithTimeZone>,
) -> Vec<Range<TimestampWithTimeZone>> {
    lanque_range_subtract(bounds, ranges_in)
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_range_total_seconds(
    ranges_in: Array<Range<TimestampWithTimeZone>>,
) -> f64 {
    ranges::total_seconds(collect_spans(ranges_in))
}

#[pg_extern(immutable, parallel_safe)]
fn lanque_range_overlap_seconds(
    a: Array<Range<TimestampWithTimeZone>>,
    b: Array<Range<TimestampWithTimeZone>>,
) -> f64 {
    ranges::overlap_seconds(collect_spans(a), collect_spans(b))
}
