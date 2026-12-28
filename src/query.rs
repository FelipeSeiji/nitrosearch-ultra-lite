// Matching on normalized names. Numeric filters never wrap on large input.
fn number(s: &[u8]) -> Option<u64> {
    if s.is_empty() {
        return None;
    }
    let mut v = 0u64;
    for &c in s {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((c - 48) as u64)?;
    }
    Some(v)
}
fn size(s: &[u8]) -> Option<u64> {
    let n = s.iter().take_while(|c| c.is_ascii_digit()).count();
    let scale = match &s[n..] {
        b"" | b"b" => 1,
        b"k" | b"kb" => 1000,
        b"m" | b"mb" => 1000000,
        b"g" | b"gb" => 1000000000,
        b"t" | b"tb" => 1000000000000,
        b"kib" => 1024,
        b"mib" => 1048576,
        b"gib" => 1073741824,
        _ => return None,
    };
    number(&s[..n])?.checked_mul(scale)
}
// Days since Unix epoch in the proleptic Gregorian calendar.
fn day(s: &[u8]) -> Option<i64> {
    if s.len() != 10 || s[4] != 45 || s[7] != 45 {
        return None;
    }
    let y = number(&s[..4])? as i64;
    let m = number(&s[5..7])? as usize;
    let d = number(&s[8..])? as i64;
    if y == 0 || !(1..=12).contains(&m) {
        return None;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if d == 0 || d > months[m - 1] {
        return None;
    }
    let a = y - 1;
    Some(a * 365 + a / 4 - a / 100 + a / 400 + months[..m - 1].iter().sum::<i64>() + d - 719163)
}
fn compare<T: Ord>(s: &[u8], value: T, parse: fn(&[u8]) -> Option<T>) -> bool {
    for op in [b">=".as_slice(), b"<=", b">", b"<", b"=", b""] {
        if let Some(rest) = s.strip_prefix(op) {
            let Some(limit) = parse(rest) else {
                return false;
            };
            return match op {
                b">=" => value >= limit,
                b"<=" => value <= limit,
                b">" => value > limit,
                b"<" => value < limit,
                _ => value == limit,
            };
        }
    }
    false
}
fn contains(text: &[u8], pat: &[u8]) -> bool {
    if pat.is_empty() {
        return true;
    }
    if !pat.contains(&42) && !pat.contains(&63) {
        return text.windows(pat.len()).any(|w| w == pat);
    }
    let (mut i, mut j, mut star, mut retry) = (0, 0, None, 0);
    while i < text.len() {
        if pat.get(j) == Some(&42) {
            j += 1;
            star = Some(j);
            retry = i
        } else if j < pat.len() && (pat[j] == 63 || pat[j] == text[i]) {
            i += 1;
            j += 1
        } else if let Some(k) = star {
            retry += 1;
            i = retry;
            j = k
        } else {
            return false;
        }
    }
    pat[j..].iter().all(|&c| c == 42)
}
pub struct Entry<'a> {
    pub name: &'a [u8],
    pub dir: &'a [u8],
    pub folder: bool,
    pub bytes: u64,
    pub modified: i64,
}
impl Entry<'_> {
    fn term(&self, t: &[u8]) -> bool {
        if let Some(s) = t.strip_prefix(b"ext:") {
            return !self.folder
                && self.name.iter().rposition(|&b| b == 46).is_some_and(|i| {
                    s.split(|&b| b == 59 || b == 44)
                        .any(|e| !e.is_empty() && e == &self.name[i + 1..])
                });
        }
        if let Some(s) = t.strip_prefix(b"path:") {
            let mut buf = [0; 4096];
            let n = super::convert(self.dir, &mut buf, true);
            return contains(&buf[..n], s);
        }
        if let Some(s) = t.strip_prefix(b"size:") {
            return !self.folder && compare(s, self.bytes, size);
        }
        if let Some(s) = t.strip_prefix(b"dm:").or_else(|| t.strip_prefix(b"date:")) {
            return compare(s, self.modified.div_euclid(86400), day);
        }
        if let Some(s) = t.strip_prefix(b"folder:") {
            return self.folder && contains(self.name, s);
        }
        if let Some(s) = t.strip_prefix(b"file:") {
            return !self.folder && contains(self.name, s);
        }
        contains(self.name, t)
    }
    pub fn matches(&self, q: &[u8]) -> bool {
        let mut group = true;
        let mut terms = false;
        let mut any = false;
        for word in q
            .split(|v| v.is_ascii_whitespace())
            .filter(|t| !t.is_empty())
        {
            if word == b"|" || word == b"or" {
                if terms && group {
                    return true;
                }
                group = true;
                terms = false;
                continue;
            }
            any = true;
            terms = true;
            if group {
                group = if let Some(t) = word.strip_prefix(b"!") {
                    !self.term(t)
                } else {
                    self.term(word)
                }
            }
        }
        !any || (terms && group)
    }
}
