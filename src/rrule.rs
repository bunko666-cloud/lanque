//! RFC 5545 RRULE expansion on calendar dates (lanque 0.2.0).
//!
//! Supported parts: FREQ (DAILY, WEEKLY, MONTHLY, YEARLY), INTERVAL, COUNT, UNTIL,
//! BYDAY, BYMONTHDAY, BYMONTH, WKST.
//! Dates are PostgreSQL epoch days (2000-01-01 = 0).

use chrono::{Datelike, Duration, NaiveDate};

const MAX_SCAN: i64 = 200_000;
const HARD_CAP: i32 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

struct Rule {
    freq: Freq,
    interval: i32,
    count: Option<i32>,
    until: Option<i32>,
    byday: Vec<(Option<i32>, u32)>, // (ordinal, weekday Mon=0)
    bymonthday: Vec<i32>,
    bymonth: Vec<u32>,
    wkst: u32,
}

fn err(msg: impl Into<String>) -> String {
    format!("lanque_rrule_expand: {}", msg.into())
}

fn pg_to_naive(pg_day: i32) -> Result<NaiveDate, String> {
    // inverse of calendar::naive_to_pg_date
    let ce_days = pg_day + 719_163 + 10_957;
    NaiveDate::from_num_days_from_ce_opt(ce_days)
        .ok_or_else(|| err(format!("date is out of range ({pg_day})")))
}

fn naive_to_pg(d: NaiveDate) -> i32 {
    d.num_days_from_ce() - 719_163 - 10_957
}

fn weekday_code(s: &str) -> Option<u32> {
    match s {
        "MO" => Some(0),
        "TU" => Some(1),
        "WE" => Some(2),
        "TH" => Some(3),
        "FR" => Some(4),
        "SA" => Some(5),
        "SU" => Some(6),
        _ => None,
    }
}

fn parse_byday_item(item: &str) -> Result<(Option<i32>, u32), String> {
    let item = item.trim();
    if item.len() < 2 {
        return Err(err(format!("invalid BYDAY value \"{item}\"")));
    }
    let code = &item[item.len() - 2..];
    let wd = weekday_code(code).ok_or_else(|| err(format!("invalid BYDAY value \"{item}\"")))?;
    let prefix = &item[..item.len() - 2];
    if prefix.is_empty() {
        return Ok((None, wd));
    }
    let n: i32 = prefix
        .parse()
        .map_err(|_| err(format!("invalid BYDAY ordinal in \"{item}\"")))?;
    if n == 0 || !(-53..=53).contains(&n) {
        return Err(err(format!("BYDAY ordinal must be between -53 and 53 and not 0, got \"{item}\"")));
    }
    Ok((Some(n), wd))
}

fn parse_until(v: &str) -> Result<i32, String> {
    let v = v.trim().trim_end_matches('Z');
    let date_part = v.split('T').next().unwrap_or(v);
    if date_part.len() != 8 || !date_part.chars().all(|c| c.is_ascii_digit()) {
        return Err(err(format!("UNTIL must be YYYYMMDD or YYYYMMDDTHHMMSSZ, got \"{v}\"")));
    }
    let y: i32 = date_part[0..4].parse().unwrap();
    let m: u32 = date_part[4..6].parse().unwrap();
    let d: u32 = date_part[6..8].parse().unwrap();
    let nd = NaiveDate::from_ymd_opt(y, m, d)
        .ok_or_else(|| err(format!("UNTIL is not a valid date: \"{date_part}\"")))?;
    Ok(naive_to_pg(nd))
}

fn parse_rule(raw: &str) -> Result<Rule, String> {
    let mut text = raw.trim();
    if let Some(rest) = text.strip_prefix("RRULE:") {
        text = rest.trim();
    }
    if text.is_empty() {
        return Err(err("rrule must not be empty"));
    }
    let mut freq = None;
    let mut interval = 1i32;
    let mut count = None;
    let mut until = None;
    let mut byday = Vec::new();
    let mut bymonthday = Vec::new();
    let mut bymonth = Vec::new();
    let mut wkst = 0u32;
    let mut seen = std::collections::BTreeSet::new();

    for part in text.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| err(format!("rule part \"{part}\" must be KEY=VALUE")))?;
        let k = k.trim().to_ascii_uppercase();
        let v = v.trim();
        if !seen.insert(k.clone()) {
            return Err(err(format!("duplicate rule part {k}")));
        }
        match k.as_str() {
            "FREQ" => {
                freq = Some(match v.to_ascii_uppercase().as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    other => {
                        return Err(err(format!(
                            "FREQ must be DAILY, WEEKLY, MONTHLY or YEARLY, got \"{other}\""
                        )))
                    }
                });
            }
            "INTERVAL" => {
                interval = v
                    .parse()
                    .map_err(|_| err(format!("INTERVAL must be an integer, got \"{v}\"")))?;
                if interval < 1 || interval > 1000 {
                    return Err(err(format!("INTERVAL must be between 1 and 1000, got {interval}")));
                }
            }
            "COUNT" => {
                let c: i32 = v
                    .parse()
                    .map_err(|_| err(format!("COUNT must be an integer, got \"{v}\"")))?;
                if c < 1 || c > HARD_CAP {
                    return Err(err(format!("COUNT must be between 1 and {HARD_CAP}, got {c}")));
                }
                count = Some(c);
            }
            "UNTIL" => until = Some(parse_until(v)?),
            "BYDAY" => {
                for item in v.split(',') {
                    byday.push(parse_byday_item(item)?);
                }
                if byday.is_empty() {
                    return Err(err("BYDAY must not be empty"));
                }
            }
            "BYMONTHDAY" => {
                for item in v.split(',') {
                    let n: i32 = item
                        .trim()
                        .parse()
                        .map_err(|_| err(format!("BYMONTHDAY must be an integer, got \"{item}\"")))?;
                    if n == 0 || !(-31..=31).contains(&n) {
                        return Err(err(format!(
                            "BYMONTHDAY must be between -31 and 31 and not 0, got {n}"
                        )));
                    }
                    bymonthday.push(n);
                }
            }
            "BYMONTH" => {
                for item in v.split(',') {
                    let n: u32 = item
                        .trim()
                        .parse()
                        .map_err(|_| err(format!("BYMONTH must be an integer, got \"{item}\"")))?;
                    if !(1..=12).contains(&n) {
                        return Err(err(format!("BYMONTH must be between 1 and 12, got {n}")));
                    }
                    bymonth.push(n);
                }
            }
            "WKST" => {
                wkst = weekday_code(&v.to_ascii_uppercase())
                    .ok_or_else(|| err(format!("WKST must be MO..SU, got \"{v}\"")))?;
            }
            other => {
                return Err(err(format!(
                    "unsupported rule part {other}; supported parts are FREQ, INTERVAL, COUNT, UNTIL, BYDAY, BYMONTHDAY, BYMONTH, WKST"
                )));
            }
        }
    }
    let freq = freq.ok_or_else(|| err("FREQ is required"))?;
    if count.is_some() && until.is_some() {
        return Err(err("COUNT and UNTIL must not both be present"));
    }
    if matches!(freq, Freq::Daily) && byday.iter().any(|(ord, _)| ord.is_some()) {
        return Err(err("BYDAY ordinals are not allowed with FREQ=DAILY"));
    }
    if matches!(freq, Freq::Weekly) && byday.iter().any(|(ord, _)| ord.is_some()) {
        return Err(err("BYDAY ordinals are not allowed with FREQ=WEEKLY"));
    }
    if !bymonthday.is_empty() && matches!(freq, Freq::Daily | Freq::Weekly) {
        return Err(err("BYMONTHDAY is only supported with FREQ=MONTHLY or FREQ=YEARLY"));
    }
    Ok(Rule {
        freq,
        interval,
        count,
        until,
        byday,
        bymonthday,
        bymonth,
        wkst,
    })
}

fn weekday_mon0(d: NaiveDate) -> u32 {
    d.weekday().num_days_from_monday()
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
    (first_next - Duration::days(1)).day()
}

fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let idx = year * 12 + (month as i32 - 1) + delta;
    let y = idx.div_euclid(12);
    let m = idx.rem_euclid(12) as u32 + 1;
    (y, m)
}

fn month_matches(rule: &Rule, month: u32) -> bool {
    rule.bymonth.is_empty() || rule.bymonth.contains(&month)
}

fn monthday_matches(rule: &Rule, day: u32, dim: u32) -> bool {
    if rule.bymonthday.is_empty() {
        return true;
    }
    rule.bymonthday.iter().any(|n| {
        if *n > 0 {
            *n as u32 == day
        } else {
            (dim as i32 + *n + 1) as u32 == day
        }
    })
}

fn byday_matches_in_month(rule: &Rule, d: NaiveDate) -> bool {
    if rule.byday.is_empty() {
        return true;
    }
    let wd = weekday_mon0(d);
    let dim = days_in_month(d.year(), d.month());
    rule.byday.iter().any(|(ord, want)| {
        if wd != *want {
            return false;
        }
        match ord {
            None => true,
            Some(n) if *n > 0 => {
                let nth = (d.day() - 1) / 7 + 1;
                nth as i32 == *n
            }
            Some(n) => {
                let from_end = (dim - d.day()) / 7 + 1;
                -((from_end) as i32) == *n
            }
        }
    })
}

fn byday_matches_in_year(rule: &Rule, d: NaiveDate) -> bool {
    if rule.byday.is_empty() {
        return true;
    }
    let wd = weekday_mon0(d);
    let doy = d.ordinal();
    let diy = if NaiveDate::from_ymd_opt(d.year(), 12, 31).unwrap().ordinal() == 366 {
        366
    } else {
        365
    };
    rule.byday.iter().any(|(ord, want)| {
        if wd != *want {
            return false;
        }
        match ord {
            None => true,
            Some(n) if *n > 0 => doy as i32 == (*n - 1) * 7 + 1 || {
                // nth occurrence of weekday in the year
                let first = NaiveDate::from_ymd_opt(d.year(), 1, 1).unwrap();
                let first_wd = weekday_mon0(first);
                let delta = (*want + 7 - first_wd) % 7;
                let nth_doy = 1 + delta + ((*n as u32) - 1) * 7;
                doy == nth_doy
            },
            Some(n) => {
                let last = NaiveDate::from_ymd_opt(d.year(), 12, 31).unwrap();
                let last_wd = weekday_mon0(last);
                let back = (last_wd + 7 - *want) % 7;
                let nth_from_end = (-*n) as u32;
                let target = diy - back - (nth_from_end - 1) * 7;
                doy == target
            }
        }
    })
}

fn week_start(d: NaiveDate, wkst: u32) -> NaiveDate {
    let wd = weekday_mon0(d);
    let back = (wd + 7 - wkst) % 7;
    d - Duration::days(back as i64)
}

/// Expand an RRULE from dtstart, limited by COUNT, UNTIL and window_end.
pub fn expand(
    dtstart_pg: i32,
    rrule: &str,
    window_end_pg: Option<i32>,
    max_results: i32,
) -> Result<Vec<i32>, String> {
    if max_results < 1 || max_results > HARD_CAP {
        return Err(err(format!(
            "max_results must be between 1 and {HARD_CAP}, got {max_results}"
        )));
    }
    let rule = parse_rule(rrule)?;
    if rule.count.is_none() && rule.until.is_none() && window_end_pg.is_none() {
        return Err(err(
            "rule has neither COUNT nor UNTIL; pass window_end to bound the expansion",
        ));
    }
    if let Some(end) = window_end_pg {
        if end < dtstart_pg {
            return Err(err("window_end must not be earlier than dtstart"));
        }
    }
    let start = pg_to_naive(dtstart_pg)?;
    let limit = rule.count.unwrap_or(max_results).min(max_results);

    let mut out = Vec::new();
    let mut scanned = 0i64;

    let consider = |day: NaiveDate, out: &mut Vec<i32>| -> Result<bool, String> {
        let pg = naive_to_pg(day);
        if pg < dtstart_pg {
            return Ok(true);
        }
        if let Some(u) = rule.until {
            if pg > u {
                return Ok(false);
            }
        }
        if let Some(w) = window_end_pg {
            if pg > w {
                return Ok(false);
            }
        }
        if out.last().copied() != Some(pg) {
            out.push(pg);
        }
        Ok((out.len() as i32) < limit)
    };

    match rule.freq {
        Freq::Daily => {
            let mut cur = start;
            loop {
                scanned += 1;
                if scanned > MAX_SCAN {
                    return Err(err("expansion scanned too many days"));
                }
                let month_ok = month_matches(&rule, cur.month());
                let wd_ok = rule.byday.is_empty()
                    || rule.byday.iter().any(|(_, wd)| *wd == weekday_mon0(cur));
                if month_ok && wd_ok {
                    if !consider(cur, &mut out)? {
                        break;
                    }
                } else if let Some(u) = rule.until.or(window_end_pg) {
                    if naive_to_pg(cur) > u {
                        break;
                    }
                }
                cur += Duration::days(rule.interval as i64);
                if let Some(end) = window_end_pg.or(rule.until) {
                    if naive_to_pg(cur) > end && rule.count.is_none() {
                        // continue only if count drives us; otherwise stop past end
                        if naive_to_pg(cur) > end {
                            break;
                        }
                    }
                }
                if rule.count.is_none() && window_end_pg.is_none() && rule.until.is_none() {
                    break;
                }
                // safety if interval walks forever without hitting filters producing output
                if rule.count.is_some() && scanned > MAX_SCAN {
                    break;
                }
            }
        }
        Freq::Weekly => {
            let anchor = week_start(start, rule.wkst);
            let mut week = 0i32;
            loop {
                scanned += 1;
                if scanned > MAX_SCAN {
                    return Err(err("expansion scanned too many weeks"));
                }
                let base = anchor + Duration::weeks((week as i64) * (rule.interval as i64));
                let mut days: Vec<NaiveDate> = Vec::new();
                if rule.byday.is_empty() {
                    days.push(start + Duration::weeks((week as i64) * (rule.interval as i64)));
                } else {
                    for offset in 0..7 {
                        let d = base + Duration::days(offset);
                        if rule.byday.iter().any(|(_, wd)| *wd == weekday_mon0(d))
                            && month_matches(&rule, d.month())
                        {
                            days.push(d);
                        }
                    }
                }
                days.sort();
                let mut stop = false;
                for d in days {
                    if !month_matches(&rule, d.month()) {
                        continue;
                    }
                    if !consider(d, &mut out)? {
                        stop = true;
                        break;
                    }
                }
                if stop {
                    break;
                }
                let probe = base + Duration::days(6);
                if let Some(end) = window_end_pg.map(|w| match rule.until {
                    Some(u) => w.min(u),
                    None => w,
                }).or(rule.until) {
                    if naive_to_pg(base) > end && naive_to_pg(probe) > end {
                        break;
                    }
                }
                week += 1;
            }
        }
        Freq::Monthly => {
            let mut step = 0i32;
            loop {
                scanned += 1;
                if scanned > MAX_SCAN {
                    return Err(err("expansion scanned too many months"));
                }
                let (y, m) = add_months(start.year(), start.month(), step * rule.interval);
                if let Some(first) = NaiveDate::from_ymd_opt(y, m, 1) {
                    if let Some(end) = window_end_pg.map(|w| rule.until.map(|u| w.min(u)).unwrap_or(w)).or(rule.until) {
                        if naive_to_pg(first) > end {
                            break;
                        }
                    }
                    if month_matches(&rule, m) {
                        let dim = days_in_month(y, m);
                        let mut cands: Vec<NaiveDate> = Vec::new();
                        if !rule.bymonthday.is_empty() || !rule.byday.is_empty() {
                            for day in 1..=dim {
                                let d = NaiveDate::from_ymd_opt(y, m, day).unwrap();
                                let md_ok = if rule.bymonthday.is_empty() {
                                    true
                                } else {
                                    monthday_matches(&rule, day, dim)
                                };
                                let bd_ok = byday_matches_in_month(&rule, d);
                                if md_ok && bd_ok {
                                    // if both filters present, RFC says BYMONTHDAY limits BYDAY? 
                                    // Intersection is the conservative reading when both are set.
                                    cands.push(d);
                                }
                            }
                        } else if start.day() <= dim {
                            cands.push(NaiveDate::from_ymd_opt(y, m, start.day()).unwrap());
                        }
                        cands.sort();
                        let mut stop = false;
                        for d in cands {
                            if !consider(d, &mut out)? {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            break;
                        }
                    }
                } else {
                    break;
                }
                step += 1;
            }
        }
        Freq::Yearly => {
            let mut step = 0i32;
            loop {
                scanned += 1;
                if scanned > MAX_SCAN {
                    return Err(err("expansion scanned too many years"));
                }
                let y = start.year() + step * rule.interval;
                let Some(jan1) = NaiveDate::from_ymd_opt(y, 1, 1) else { break };
                if let Some(end) = window_end_pg.map(|w| rule.until.map(|u| w.min(u)).unwrap_or(w)).or(rule.until) {
                    if naive_to_pg(jan1) > end {
                        break;
                    }
                }
                let mut cands = Vec::new();
                let months: Vec<u32> = if rule.bymonth.is_empty() {
                    vec![start.month()]
                } else {
                    let mut m = rule.bymonth.clone();
                    m.sort();
                    m.dedup();
                    m
                };
                let expanded_by_day = !rule.byday.is_empty() || !rule.bymonthday.is_empty();
                if !expanded_by_day {
                    for m in months {
                        let dim = days_in_month(y, m);
                        if start.day() <= dim {
                            cands.push(NaiveDate::from_ymd_opt(y, m, start.day()).unwrap());
                        }
                    }
                } else if rule.bymonth.is_empty() && rule.bymonthday.is_empty() && rule.byday.iter().any(|(o, _)| o.is_some()) {
                    // ordinal weekday across the year
                    let diy = NaiveDate::from_ymd_opt(y, 12, 31).unwrap().ordinal();
                    for doy in 1..=diy {
                        let d = NaiveDate::from_yo_opt(y, doy).unwrap();
                        if byday_matches_in_year(&rule, d) {
                            cands.push(d);
                        }
                    }
                } else if rule.bymonth.is_empty() && !rule.byday.is_empty() && rule.byday.iter().all(|(o, _)| o.is_none()) && rule.bymonthday.is_empty() {
                    // every listed weekday in the year
                    let diy = NaiveDate::from_ymd_opt(y, 12, 31).unwrap().ordinal();
                    for doy in 1..=diy {
                        let d = NaiveDate::from_yo_opt(y, doy).unwrap();
                        if rule.byday.iter().any(|(_, wd)| *wd == weekday_mon0(d)) {
                            cands.push(d);
                        }
                    }
                } else {
                    for m in months {
                        let dim = days_in_month(y, m);
                        for day in 1..=dim {
                            let d = NaiveDate::from_ymd_opt(y, m, day).unwrap();
                            let md_ok = rule.bymonthday.is_empty() || monthday_matches(&rule, day, dim);
                            let bd_ok = byday_matches_in_month(&rule, d);
                            if md_ok && bd_ok {
                                cands.push(d);
                            }
                        }
                    }
                }
                cands.sort();
                cands.dedup();
                let mut stop = false;
                for d in cands {
                    if !consider(d, &mut out)? {
                        stop = true;
                        break;
                    }
                }
                if stop {
                    break;
                }
                step += 1;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pg(y: i32, m: u32, d: u32) -> i32 {
        naive_to_pg(NaiveDate::from_ymd_opt(y, m, d).unwrap())
    }
    fn show(days: &[i32]) -> Vec<String> {
        days.iter()
            .map(|d| pg_to_naive(*d).unwrap().to_string())
            .collect()
    }

    #[test]
    fn daily_count() {
        let got = expand(pg(2026, 1, 1), "FREQ=DAILY;COUNT=3", None, 100).unwrap();
        assert_eq!(show(&got), vec!["2026-01-01", "2026-01-02", "2026-01-03"]);
    }

    #[test]
    fn weekly_byday() {
        // 2026-01-05 is Monday
        let got = expand(
            pg(2026, 1, 5),
            "FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4",
            None,
            100,
        )
        .unwrap();
        assert_eq!(
            show(&got),
            vec!["2026-01-05", "2026-01-07", "2026-01-12", "2026-01-14"]
        );
    }

    #[test]
    fn monthly_last_day() {
        let got = expand(pg(2026, 1, 31), "FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3", None, 100).unwrap();
        assert_eq!(show(&got), vec!["2026-01-31", "2026-02-28", "2026-03-31"]);
    }

    #[test]
    fn monthly_second_tuesday() {
        let got = expand(pg(2026, 1, 1), "FREQ=MONTHLY;BYDAY=2TU;COUNT=3", None, 100).unwrap();
        assert_eq!(show(&got), vec!["2026-01-13", "2026-02-10", "2026-03-10"]);
    }

    #[test]
    fn unbounded_requires_window() {
        let e = expand(pg(2026, 1, 1), "FREQ=DAILY", None, 10).unwrap_err();
        assert!(e.contains("window_end"));
    }
}
