// Half-open intervals, in UTC. Calendar months are not treated as 30 days.
use super::{
    date,
    query::{day, number},
};
fn month(y: i64, m: i64) -> Option<i64> {
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    if !(1..=9999).contains(&y) {
        return None;
    }
    let mut a = *b"0000-00-01";
    for (mut v, i, n) in [(y, 3, 4), (m, 6, 2)] {
        for k in 0..n {
            a[i - k] += (v % 10) as u8;
            v /= 10
        }
    }
    Some(day(&a)? * 86400)
}
fn num(s: &[u8]) -> Option<i64> {
    i64::try_from(number(s)?).ok()
}
pub fn span(s: &[u8], now: i64) -> Option<(i64, i64)> {
    let today = now.div_euclid(86400) * 86400;
    let current = date(now);
    let y = num(&current[..4])?;
    let m = num(&current[5..7])?;
    if matches!(s, b"today" | b"yesterday") {
        let a = today - if s == b"today" { 0 } else { 86400 };
        return Some((a, a + 86400));
    }
    for (i, name) in [
        b"monday".as_slice(),
        b"tuesday",
        b"wednesday",
        b"thursday",
        b"friday",
        b"saturday",
        b"sunday",
    ]
    .iter()
    .enumerate()
    {
        if s == *name || s == &name[..3] {
            let a = today - (today / 86400 + 3 - i as i64).rem_euclid(7) * 86400;
            return Some((a, a + 86400));
        }
    }
    for (i, name) in [
        b"january".as_slice(),
        b"february",
        b"march",
        b"april",
        b"may",
        b"june",
        b"july",
        b"august",
        b"september",
        b"october",
        b"november",
        b"december",
    ]
    .iter()
    .enumerate()
    {
        if s == *name || s == &name[..3] {
            return Some((month(y, i as i64 + 1)?, month(y, i as i64 + 2)?));
        }
    }
    for pref in [
        b"inthelast".as_slice(),
        b"previous",
        b"prev",
        b"last",
        b"this",
    ] {
        if let Some(rest) = s.strip_prefix(pref) {
            let mut k = rest.iter().take_while(|c| c.is_ascii_digit()).count();
            let mut n = if k == 0 { 1 } else { num(&rest[..k])? };
            if k == 0 {
                for (w, v) in [
                    (b"one".as_slice(), 1),
                    (b"two", 2),
                    (b"three", 3),
                    (b"four", 4),
                    (b"five", 5),
                    (b"six", 6),
                    (b"seven", 7),
                    (b"eight", 8),
                    (b"nine", 9),
                    (b"ten", 10),
                    (b"dozen", 12),
                    (b"hundred", 100),
                ] {
                    if rest.starts_with(w) {
                        k = w.len();
                        n = v;
                        break;
                    }
                }
            }
            if !(1..=1000000).contains(&n) {
                return None;
            }
            let unit = rest[k..].strip_suffix(b"s").unwrap_or(&rest[k..]);
            let this = pref == b"this";
            let prev = pref.starts_with(b"prev");
            if unit == b"month" || unit == b"year" {
                let (base, step) = if unit == b"month" { (m, 1) } else { (1, 12) };
                if this {
                    return Some((month(y, base)?, month(y, base + step)?));
                }
                let a = month(y, base - step * n)?;
                if prev {
                    return Some((a, month(y, base)?));
                }
                let shifted = (a + now - month(y, base)?).min(month(y, base - step * n + 1)? - 1);
                return Some((shifted, now + 1));
            }
            let step = match unit {
                b"week" => 604800,
                b"day" => 86400,
                b"hour" => 3600,
                b"minute" | b"min" => 60,
                b"second" | b"sec" => 1,
                _ => return None,
            };
            let start = if step == 604800 {
                today - (today / 86400 + 3).rem_euclid(7) * 86400
            } else {
                now.div_euclid(step) * step
            };
            return Some(if this {
                (start, start + step)
            } else if prev {
                (start - step * n, start)
            } else {
                (now - step * n, now + 1)
            });
        }
    }
    if s.len() == 4 {
        let y = num(s)?;
        return Some((month(y, 1)?, month(y + 1, 1)?));
    }
    if s.len() == 7 && s[4] == 45 {
        let y = num(&s[..4])?;
        let m = num(&s[5..])?;
        if !(1..=12).contains(&m) {
            return None;
        }
        return Some((month(y, m)?, month(y, m + 1)?));
    }
    let mut a = day(s.get(..10)?)? * 86400;
    if s.len() == 10 {
        return Some((a, a + 86400));
    }
    if !matches!(s[10], 32 | 84 | 116) {
        return None;
    }
    let mut step = 3600;
    for (i, part) in s[11..].split(|&b| b == 58).enumerate() {
        if i > 2 {
            return None;
        }
        let v = num(part)?;
        if v >= if i == 0 { 24 } else { 60 } {
            return None;
        }
        step = [3600, 60, 1][i];
        a += v * step;
    }
    Some((a, a + step))
}
