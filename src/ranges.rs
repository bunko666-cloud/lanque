/// Closed-open half-bounded intervals in PostgreSQL timestamptz microseconds: [lo, hi)
/// Uses i64::MIN / i64::MAX for unbounded ends when applicable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub lo: i64, // inclusive (or i64::MIN for -infinity)
    pub hi: i64, // exclusive (or i64::MAX for +infinity)
}

impl Span {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.lo >= self.hi
    }
}

/// Merge overlapping or adjacent half-open spans [lo, hi) in O(n log n).
pub fn merge_spans(mut spans: Vec<Span>) -> Vec<Span> {
    spans.retain(|s| !s.is_empty());
    if spans.is_empty() {
        return Vec::new();
    }
    spans.sort_unstable_by(|a, b| a.lo.cmp(&b.lo).then_with(|| a.hi.cmp(&b.hi)));
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    let mut cur = spans[0];
    for s in spans.into_iter().skip(1) {
        if s.lo <= cur.hi {
            if s.hi > cur.hi {
                cur.hi = s.hi;
            }
        } else {
            out.push(cur);
            cur = s;
        }
    }
    out.push(cur);
    out
}

/// Subtract merged cuts from a single base span.
pub fn subtract_spans(base: Span, cuts: Vec<Span>) -> Vec<Span> {
    if base.is_empty() {
        return Vec::new();
    }
    let merged = merge_spans(cuts);
    let mut out = Vec::new();
    let mut cursor = base.lo;
    for c in merged {
        if c.hi <= cursor {
            continue;
        }
        if c.lo >= base.hi {
            break;
        }
        if c.lo > cursor {
            out.push(Span { lo: cursor, hi: c.lo });
        }
        cursor = c.hi.min(base.hi);
        if cursor >= base.hi {
            break;
        }
    }
    if cursor < base.hi {
        out.push(Span { lo: cursor, hi: base.hi });
    }
    out
}

/// Total duration in seconds across merged spans.
pub fn total_seconds(spans: Vec<Span>) -> f64 {
    let merged = merge_spans(spans);
    let total_us: i128 = merged.iter().map(|s| (s.hi as i128) - (s.lo as i128)).sum();
    (total_us as f64) / 1_000_000.0
}

/// Two-pointer intersection total seconds of two span sets in O((n+m) log(n+m)).
pub fn overlap_seconds(a: Vec<Span>, b: Vec<Span>) -> f64 {
    let ma = merge_spans(a);
    let mb = merge_spans(b);
    let (mut i, mut j) = (0usize, 0usize);
    let mut total_us: i128 = 0;
    while i < ma.len() && j < mb.len() {
        let lo = ma[i].lo.max(mb[j].lo);
        let hi = ma[i].hi.min(mb[j].hi);
        if hi > lo {
            total_us += (hi as i128) - (lo as i128);
        }
        if ma[i].hi < mb[j].hi {
            i += 1;
        } else {
            j += 1;
        }
    }
    (total_us as f64) / 1_000_000.0
}
