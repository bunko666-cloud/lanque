use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

/// PostgreSQL epoch: 2000-01-01 00:00:00 UTC
pub const PG_EPOCH_UNIX_SECS: i64 = 946_684_800;
/// Days from Unix epoch (1970-01-01) to PG epoch (2000-01-01)
pub const PG_EPOCH_UNIX_DAYS: i32 = 10_957;
/// Microseconds per day
pub const US_PER_DAY: i64 = 86_400_000_000;

/// PG epoch (2000-01-01) was a Saturday (Mon=0..Sat=5, Sun=6).
#[inline]
pub fn pg_day_weekday(pg_day: i32) -> i32 {
    (pg_day + 5).rem_euclid(7)
}

#[inline]
pub fn naive_to_pg_date(d: NaiveDate) -> i32 {
    d.num_days_from_ce() - 719_163 - PG_EPOCH_UNIX_DAYS
}

#[inline]
pub fn pg_tstz_to_utc_micros(pg_micros: i64) -> i64 {
    pg_micros + PG_EPOCH_UNIX_SECS * 1_000_000
}

#[inline]
pub fn utc_micros_to_pg_tstz(utc_micros: i64) -> i64 {
    utc_micros - PG_EPOCH_UNIX_SECS * 1_000_000
}

#[inline]
pub fn pg_time_to_micros(t: pgrx::datum::Time) -> i64 {
    i64::from(t)
}

#[inline]
pub fn micros_to_naive_time(us: i64) -> NaiveTime {
    let clamped = us.clamp(0, 86_399_999_999);
    let secs = (clamped / 1_000_000) as u32;
    let rem_us = (clamped % 1_000_000) as u32;
    NaiveTime::from_num_seconds_from_midnight_opt(secs, rem_us * 1000).unwrap()
}

/// Fast-path for common fixed-offset (non-DST) timezones, returning offset in microseconds.
#[inline]
pub fn fixed_tz_offset_us(tz_name: &str) -> Option<i64> {
    let secs: i64 = match tz_name {
        "Asia/Taipei" | "Asia/Shanghai" | "Asia/Singapore" | "Asia/Hong_Kong" | "Asia/Manila" => 8 * 3600,
        "UTC" | "Etc/UTC" | "GMT" => 0,
        "Asia/Tokyo" | "Asia/Seoul" => 9 * 3600,
        "Asia/Bangkok" | "Asia/Ho_Chi_Minh" | "Asia/Jakarta" => 7 * 3600,
        "Asia/Kolkata" => 5 * 3600 + 1800,
        _ => return None,
    };
    Some(secs * 1_000_000)
}

pub fn parse_tz(tz_name: &str) -> Result<Tz, String> {
    tz_name
        .parse::<Tz>()
        .map_err(|_| format!("lanque: unknown timezone '{}'", tz_name))
}

#[inline]
pub fn is_business_day_pg(pg_day: i32, holidays: &[i32], makeups: &[i32]) -> bool {
    if holidays.contains(&pg_day) {
        return false;
    }
    if makeups.contains(&pg_day) {
        return true;
    }
    pg_day_weekday(pg_day) < 5
}

pub fn add_business_days_pg(start: i32, n: i32, holidays: &[i32], makeups: &[i32]) -> i32 {
    if n == 0 {
        return start;
    }
    let step = if n > 0 { 1 } else { -1 };
    let mut rem = n.abs();
    let mut cur = start;
    while rem > 0 {
        cur += step;
        if is_business_day_pg(cur, holidays, makeups) {
            rem -= 1;
        }
    }
    cur
}

/// O(1) weekday math + linear scan over small holiday/makeup slices (zero heap allocation!)
pub fn business_days_between_pg(start: i32, end: i32, holidays: &[i32], makeups: &[i32]) -> i32 {
    if start > end {
        return -business_days_between_pg(end, start, holidays, makeups);
    }
    let total_days = (end - start) as i64 + 1;
    let full_weeks = total_days / 7;
    let rem_days = (total_days % 7) as i32;

    let mut count = full_weeks * 5;
    let start_wd = pg_day_weekday(start);
    for i in 0..rem_days {
        if (start_wd + i) % 7 < 5 {
            count += 1;
        }
    }

    // Deduplicate only if needed; holidays/makeups are tiny (typically <= 25 elements)
    for (idx, &h) in holidays.iter().enumerate() {
        if h >= start && h <= end && pg_day_weekday(h) < 5 && !holidays[..idx].contains(&h) {
            count -= 1;
        }
    }
    for (idx, &m) in makeups.iter().enumerate() {
        if m >= start
            && m <= end
            && pg_day_weekday(m) >= 5
            && !holidays.contains(&m)
            && !makeups[..idx].contains(&m)
        {
            count += 1;
        }
    }
    count as i32
}

pub fn next_business_day_pg(d: i32, holidays: &[i32], makeups: &[i32]) -> i32 {
    let mut cur = d;
    while !is_business_day_pg(cur, holidays, makeups) {
        cur += 1;
    }
    cur
}

pub fn month_end_business_day_pg(
    year: i32,
    month: u32,
    holidays: &[i32],
    makeups: &[i32],
) -> Result<i32, String> {
    if !(1..=12).contains(&month) {
        return Err(format!("lanque: invalid month {}", month));
    }
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1)
        .ok_or_else(|| format!("lanque: invalid year/month {}/{}", year, month))?;
    let mut cur = naive_to_pg_date(first_next) - 1;
    while !is_business_day_pg(cur, holidays, makeups) {
        cur -= 1;
    }
    Ok(cur)
}

#[inline]
fn day_work_segments_local_us(
    work_start_us: i64,
    work_end_us: i64,
    lunch_start_us: i64,
    lunch_end_us: i64,
) -> ([(i64, i64); 2], usize) {
    if work_start_us >= work_end_us {
        return ([(0, 0); 2], 0);
    }
    let has_lunch = lunch_start_us < lunch_end_us
        && lunch_start_us > work_start_us
        && lunch_end_us < work_end_us;
    if has_lunch {
        ([(work_start_us, lunch_start_us), (lunch_end_us, work_end_us)], 2)
    } else {
        ([(work_start_us, work_end_us), (0, 0)], 1)
    }
}

/// Ultra-fast O(1) fixed-offset SLA minutes (plus O(holidays) adjustment for multi-day spans)!
pub fn sla_minutes_fast(
    start_pg_us: i64,
    end_pg_us: i64,
    work_start_us: i64,
    work_end_us: i64,
    lunch_start_us: i64,
    lunch_end_us: i64,
    holidays: &[i32],
    makeups: &[i32],
    tz_name: &str,
) -> Result<f64, String> {
    if end_pg_us <= start_pg_us || work_start_us >= work_end_us {
        return Ok(0.0);
    }

    if let Some(off_us) = fixed_tz_offset_us(tz_name) {
        let s_loc = start_pg_us + off_us;
        let e_loc = end_pg_us + off_us;
        let s_day = s_loc.div_euclid(US_PER_DAY) as i32;
        let e_day = e_loc.div_euclid(US_PER_DAY) as i32;
        let (segs, nseg) = day_work_segments_local_us(work_start_us, work_end_us, lunch_start_us, lunch_end_us);
        let full_day_us: i64 = segs[..nseg].iter().map(|&(a, b)| b - a).sum();

        let mut total_us: i128 = 0;

        if s_day == e_day {
            if is_business_day_pg(s_day, holidays, makeups) {
                let s_tod = s_loc.rem_euclid(US_PER_DAY);
                let e_tod = e_loc.rem_euclid(US_PER_DAY);
                for &(a, b) in &segs[..nseg] {
                    let lo = a.max(s_tod);
                    let hi = b.min(e_tod);
                    if hi > lo {
                        total_us += (hi - lo) as i128;
                    }
                }
            }
            return Ok((total_us as f64) / 60_000_000.0);
        }

        // First partial day
        if is_business_day_pg(s_day, holidays, makeups) {
            let s_tod = s_loc.rem_euclid(US_PER_DAY);
            for &(a, b) in &segs[..nseg] {
                let lo = a.max(s_tod);
                if b > lo {
                    total_us += (b - lo) as i128;
                }
            }
        }

        // Full middle days in O(1) via business_days_between_pg!
        if e_day > s_day + 1 {
            let mid_bdays = business_days_between_pg(s_day + 1, e_day - 1, holidays, makeups) as i128;
            total_us += mid_bdays * (full_day_us as i128);
        }

        // Last partial day
        if is_business_day_pg(e_day, holidays, makeups) {
            let e_tod = e_loc.rem_euclid(US_PER_DAY);
            for &(a, b) in &segs[..nseg] {
                let hi = b.min(e_tod);
                if hi > a {
                    total_us += (hi - a) as i128;
                }
            }
        }

        return Ok((total_us as f64) / 60_000_000.0);
    }

    // DST-aware fallback via chrono-tz
    let tz = parse_tz(tz_name)?;
    let start_utc_us = pg_tstz_to_utc_micros(start_pg_us);
    let end_utc_us = pg_tstz_to_utc_micros(end_pg_us);
    let start_dt = chrono::DateTime::from_timestamp_micros(start_utc_us).unwrap().with_timezone(&tz);
    let end_dt = chrono::DateTime::from_timestamp_micros(end_utc_us).unwrap().with_timezone(&tz);

    let mut cur = start_dt.date_naive();
    let last = end_dt.date_naive();
    let (segs, nseg) = day_work_segments_local_us(work_start_us, work_end_us, lunch_start_us, lunch_end_us);
    let mut total_us: i128 = 0;

    while cur <= last {
        let pg_d = naive_to_pg_date(cur);
        if is_business_day_pg(pg_d, holidays, makeups) {
            for &(a, b) in &segs[..nseg] {
                let dt1 = NaiveDateTime::new(cur, micros_to_naive_time(a));
                let dt2 = NaiveDateTime::new(cur, micros_to_naive_time(b));
                let w1 = tz.from_local_datetime(&dt1).earliest().or_else(|| tz.from_local_datetime(&dt1).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt1)).with_timezone(&Utc).timestamp_micros();
                let w2 = tz.from_local_datetime(&dt2).earliest().or_else(|| tz.from_local_datetime(&dt2).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt2)).with_timezone(&Utc).timestamp_micros();
                let lo = w1.max(start_utc_us);
                let hi = w2.min(end_utc_us);
                if hi > lo {
                    total_us += (hi - lo) as i128;
                }
            }
        }
        cur = cur.checked_add_days(Days::new(1)).unwrap();
    }
    Ok((total_us as f64) / 60_000_000.0)
}

pub fn sla_add_minutes_fast(
    start_pg_us: i64,
    add_minutes: f64,
    work_start_us: i64,
    work_end_us: i64,
    lunch_start_us: i64,
    lunch_end_us: i64,
    holidays: &[i32],
    makeups: &[i32],
    tz_name: &str,
) -> Result<i64, String> {
    if !add_minutes.is_finite() || add_minutes < 0.0 {
        return Err("lanque: add_minutes must be finite and >= 0".to_string());
    }
    if work_start_us >= work_end_us {
        return Err("lanque: work_start must be before work_end".to_string());
    }
    let mut rem_us: i128 = (add_minutes * 60_000_000.0).round() as i128;
    if rem_us == 0 {
        return Ok(start_pg_us);
    }
    let (segs, nseg) = day_work_segments_local_us(work_start_us, work_end_us, lunch_start_us, lunch_end_us);

    if let Some(off_us) = fixed_tz_offset_us(tz_name) {
        let s_loc = start_pg_us + off_us;
        let mut cur_day = s_loc.div_euclid(US_PER_DAY) as i32;
        let s_tod = s_loc.rem_euclid(US_PER_DAY);
        let mut first = true;

        loop {
            if is_business_day_pg(cur_day, holidays, makeups) {
                for &(a, b) in &segs[..nseg] {
                    let eff_a = if first { a.max(s_tod) } else { a };
                    if b > eff_a {
                        let avail = (b - eff_a) as i128;
                        if rem_us <= avail {
                            let target_loc = (cur_day as i64) * US_PER_DAY + eff_a + (rem_us as i64);
                            return Ok(target_loc - off_us);
                        }
                        rem_us -= avail;
                    }
                }
            }
            first = false;
            cur_day += 1;
        }
    }

    let tz = parse_tz(tz_name)?;
    let start_utc_us = pg_tstz_to_utc_micros(start_pg_us);
    let start_dt = chrono::DateTime::from_timestamp_micros(start_utc_us).unwrap().with_timezone(&tz);
    let mut cur = start_dt.date_naive();

    loop {
        let pg_d = naive_to_pg_date(cur);
        if is_business_day_pg(pg_d, holidays, makeups) {
            for &(a, b) in &segs[..nseg] {
                let dt1 = NaiveDateTime::new(cur, micros_to_naive_time(a));
                let dt2 = NaiveDateTime::new(cur, micros_to_naive_time(b));
                let w1 = tz.from_local_datetime(&dt1).earliest().or_else(|| tz.from_local_datetime(&dt1).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt1)).with_timezone(&Utc).timestamp_micros();
                let w2 = tz.from_local_datetime(&dt2).earliest().or_else(|| tz.from_local_datetime(&dt2).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt2)).with_timezone(&Utc).timestamp_micros();
                let eff = w1.max(start_utc_us);
                if w2 > eff {
                    let avail = (w2 - eff) as i128;
                    if rem_us <= avail {
                        return Ok(utc_micros_to_pg_tstz(eff + (rem_us as i64)));
                    }
                    rem_us -= avail;
                }
            }
        }
        cur = cur.checked_add_days(Days::new(1)).ok_or_else(|| "lanque: date overflow".to_string())?;
    }
}

pub fn is_working_time_fast(
    pg_us: i64,
    work_start_us: i64,
    work_end_us: i64,
    lunch_start_us: i64,
    lunch_end_us: i64,
    holidays: &[i32],
    makeups: &[i32],
    tz_name: &str,
) -> Result<bool, String> {
    if work_start_us >= work_end_us {
        return Ok(false);
    }
    let (segs, nseg) = day_work_segments_local_us(work_start_us, work_end_us, lunch_start_us, lunch_end_us);
    if let Some(off_us) = fixed_tz_offset_us(tz_name) {
        let loc = pg_us + off_us;
        let d = loc.div_euclid(US_PER_DAY) as i32;
        if !is_business_day_pg(d, holidays, makeups) {
            return Ok(false);
        }
        let tod = loc.rem_euclid(US_PER_DAY);
        for &(a, b) in &segs[..nseg] {
            if tod >= a && tod < b {
                return Ok(true);
            }
        }
        return Ok(false);
    }

    let tz = parse_tz(tz_name)?;
    let utc_us = pg_tstz_to_utc_micros(pg_us);
    let dt = chrono::DateTime::from_timestamp_micros(utc_us).unwrap().with_timezone(&tz);
    let d = dt.date_naive();
    if !is_business_day_pg(naive_to_pg_date(d), holidays, makeups) {
        return Ok(false);
    }
    for &(a, b) in &segs[..nseg] {
        let dt1 = NaiveDateTime::new(d, micros_to_naive_time(a));
        let dt2 = NaiveDateTime::new(d, micros_to_naive_time(b));
        let w1 = tz.from_local_datetime(&dt1).earliest().or_else(|| tz.from_local_datetime(&dt1).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt1)).with_timezone(&Utc).timestamp_micros();
        let w2 = tz.from_local_datetime(&dt2).earliest().or_else(|| tz.from_local_datetime(&dt2).latest()).unwrap_or_else(|| tz.from_utc_datetime(&dt2)).with_timezone(&Utc).timestamp_micros();
        if utc_us >= w1 && utc_us < w2 {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn tw_holidays_for_year(year: i32) -> Vec<i32> {
    let list: &[(u32, u32)] = match year {
        2024 => &[
            (1, 1), (2, 8), (2, 9), (2, 10), (2, 11), (2, 12), (2, 13), (2, 14),
            (2, 28), (4, 4), (4, 5), (6, 10), (9, 17), (10, 10),
        ],
        2025 => &[
            (1, 1), (1, 25), (1, 26), (1, 27), (1, 28), (1, 29), (1, 30), (1, 31), (2, 1), (2, 2),
            (2, 28), (4, 3), (4, 4), (5, 30), (5, 31), (10, 6), (10, 10),
        ],
        2026 => &[
            (1, 1), (2, 16), (2, 17), (2, 18), (2, 19), (2, 20),
            (2, 27), (2, 28), (4, 3), (4, 4), (4, 5), (4, 6), (5, 1),
            (6, 19), (9, 25), (9, 28), (10, 9), (10, 10), (10, 26), (12, 25),
        ],
        2027 => &[
            (1, 1), (2, 5), (2, 6), (2, 7), (2, 8), (2, 9),
            (2, 28), (3, 1), (4, 4), (4, 5), (5, 1),
            (6, 9), (9, 15), (9, 28), (10, 10), (10, 11), (10, 25), (12, 25),
        ],
        _ => &[],
    };
    list.iter()
        .filter_map(|&(m, d)| NaiveDate::from_ymd_opt(year, m, d).map(naive_to_pg_date))
        .collect()
}

pub fn tw_makeups_for_year(year: i32) -> Vec<i32> {
    let list: &[(u32, u32)] = match year {
        2024 => &[(2, 17)],
        2025 => &[(2, 8)],
        2026 => &[],
        2027 => &[],
        _ => &[],
    };
    list.iter()
        .filter_map(|&(m, d)| NaiveDate::from_ymd_opt(year, m, d).map(naive_to_pg_date))
        .collect()
}
