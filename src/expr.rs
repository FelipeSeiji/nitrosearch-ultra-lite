use super::*;
use query::{contains, number};
const CASE: u8 = 1;
const PATH: u8 = 2;
const EXACT: u8 = 4;
const FILE: u8 = 8;
const DIR: u8 = 16;
const RE: u8 = 32;
const LITERAL: u8 = 64;
#[derive(Clone, Copy)]
enum Op {
    Term,
    And,
    Or,
    Not,
}
#[derive(Clone, Copy)]
struct Node {
    op: Op,
    a: usize,
    b: usize,
    flags: u8,
    kind: u8,
    re: usize,
    lo: i128,
    hi: i128,
}
const EMPTY: Node = Node {
    op: Op::Term,
    a: 0,
    b: 0,
    flags: 0,
    kind: 0,
    re: 0,
    lo: 0,
    hi: 0,
};
pub struct Program {
    nodes: [Node; 128],
    text: [u8; 4096],
    n: usize,
    used: usize,
    root: usize,
    rx: [pattern::Pattern; 4],
    count: usize,
    now: i64,
}
struct Input<'a> {
    s: &'a [u8],
    i: usize,
    quoted: bool,
}
impl Input<'_> {
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.i += 1
        }
    }
    fn eat(&mut self, s: &[u8]) -> bool {
        if self.s[self.i..].starts_with(s) {
            self.i += s.len();
            true
        } else {
            false
        }
    }
    fn keyword(&mut self, s: &[u8]) -> bool {
        let end = self.i + s.len();
        if self
            .s
            .get(self.i..end)
            .is_some_and(|v| v.eq_ignore_ascii_case(s))
            && self
                .s
                .get(end)
                .is_none_or(|c| c.is_ascii_whitespace() || *c == 40)
        {
            self.i = end;
            true
        } else {
            false
        }
    }
    fn token(&mut self, buf: &mut [u8], regex: bool) -> Option<usize> {
        let mut quote = false;
        let mut level = 0;
        let mut n = 0;
        self.quoted = self.peek() == 34;
        while self.i < self.s.len() {
            let c = self.peek();
            if c == 34 {
                quote = !quote;
                self.i += 1;
                continue;
            }
            if !quote {
                if c.is_ascii_whitespace() || (!regex && matches!(c, 40 | 41 | 124 | 38)) {
                    break;
                }
                if c == 40 {
                    level += 1
                }
                if c == 41 {
                    if level == 0 {
                        break;
                    }
                    level -= 1
                }
            }
            self.i += 1;
            if c == 92 && self.i < self.s.len() {
                if regex || !matches!(self.peek(), 32 | 34 | 40 | 41 | 92 | 33 | 38 | 124) {
                    *buf.get_mut(n)? = c;
                    n += 1
                }
                *buf.get_mut(n)? = self.peek();
                n += 1;
                self.i += 1;
            } else {
                *buf.get_mut(n)? = c;
                n += 1
            }
        }
        (!quote && level == 0).then_some(n)
    }
}
fn fold(s: &[u8], out: &mut [u8], case: bool) -> usize {
    if case {
        out[..s.len()].copy_from_slice(s);
        s.len()
    } else {
        convert(s, out, true)
    }
}
fn range(s: &[u8], k: u8, now: i64) -> Option<(i128, i128)> {
    let val = |v: &[u8]| -> Option<(i128, i128)> {
        if k == 3 {
            let (a, b) = calendar::span(v, now)?;
            Some((a as i128, b as i128 - 1))
        } else {
            let n = if k == 2 { query::size(v)? } else { number(v)? } as i128;
            Some((n, n))
        }
    };
    if let Some(i) = s.windows(2).position(|w| w == b"..") {
        let l = if i == 0 { i128::MIN } else { val(&s[..i])?.0 };
        let h = if i + 2 == s.len() {
            i128::MAX
        } else {
            val(&s[i + 2..])?.1
        };
        return Some((l, h));
    }
    for op in [b">=".as_slice(), b"<=", b">", b"<", b"=", b""] {
        if let Some(rest) = s.strip_prefix(op) {
            let (a, b) = val(rest)?;
            return Some(match op {
                b">=" => (a, i128::MAX),
                b"<=" => (i128::MIN, b),
                b">" => (b + 1, i128::MAX),
                b"<" => (i128::MIN, a - 1),
                _ => (a, b),
            });
        }
    }
    None
}
impl Program {
    pub const fn new() -> Self {
        Self {
            nodes: [EMPTY; 128],
            text: [0; 4096],
            n: 0,
            used: 0,
            root: 0,
            rx: [const { pattern::Pattern::new() }; 4],
            count: 0,
            now: 0,
        }
    }
    fn push(&mut self, v: Node) -> Option<usize> {
        let i = self.n;
        *self.nodes.get_mut(i)? = v;
        self.n += 1;
        Some(i)
    }
    pub fn compile(&mut self, s: &[u8], case: bool, path: bool, regex: bool) -> bool {
        self.n = 0;
        self.used = 0;
        self.count = 0;
        self.now = sys(201, 0, 0, 0) as i64;
        let flags = case as u8 | ((path as u8) << 1);
        let mut p = Input {
            s,
            i: 0,
            quoted: false,
        };
        p.space();
        if p.i == s.len() {
            return true;
        }
        let r = if regex {
            self.term(flags | RE, s, false)
        } else {
            self.parse(&mut p, flags, 0, 0)
        };
        if let Some(i) = r {
            self.root = i;
            p.space();
            regex || p.i == s.len()
        } else {
            false
        }
    }
    fn parse(&mut self, p: &mut Input, flags: u8, depth: u8, min: u8) -> Option<usize> {
        if depth > 24 {
            return None;
        }
        p.space();
        let mut left = self.atom(p, flags, depth)?;
        loop {
            p.space();
            if matches!(p.peek(), 0 | 41) {
                break;
            }
            let save = p.i;
            let or = p.eat(b"||") || p.eat(b"|") || p.keyword(b"OR");
            let prec = if or { 1 } else { 2 };
            if prec < min {
                p.i = save;
                break;
            }
            if !or {
                let _ = p.eat(b"&&") || p.keyword(b"AND");
            }
            let right = self.parse(p, flags, depth + 1, prec + 1)?;
            left = self.push(Node {
                op: if or { Op::Or } else { Op::And },
                a: left,
                b: right,
                ..EMPTY
            })?;
        }
        Some(left)
    }
    fn atom(&mut self, p: &mut Input, mut flags: u8, depth: u8) -> Option<usize> {
        let mut neg = false;
        let mut modifier = false;
        loop {
            p.space();
            if p.eat(b"!") || p.keyword(b"NOT") {
                neg = !neg;
                continue;
            }
            let old = p.i;
            while p.peek().is_ascii_alphabetic() {
                p.i += 1
            }
            let word = &p.s[old..p.i];
            if !p.eat(b":") {
                p.i = old;
                break;
            }
            match word {
                b"case" => flags |= CASE,
                b"nocase" => flags &= !CASE,
                b"path" => flags |= PATH,
                b"nopath" => flags &= !PATH,
                b"exact" => flags |= EXACT,
                b"nofileonly" | b"nofilesonly" => flags &= !FILE,
                b"nofolderonly" | b"nofoldersonly" => flags &= !DIR,
                b"file" | b"files" => flags |= FILE,
                b"folder" | b"folders" => flags |= DIR,
                b"regex" => flags |= RE,
                b"noregex" => flags &= !RE,
                _ => {
                    p.i = old;
                    break;
                }
            }
            modifier = true;
            if p.peek().is_ascii_whitespace() || matches!(p.peek(), 0 | 41) {
                break;
            }
            if flags & RE != 0 {
                break;
            }
        }
        let idx = if flags & RE == 0 && p.eat(b"(") {
            let i = self.parse(p, flags, depth + 1, 0)?;
            if !p.eat(b")") {
                return None;
            }
            i
        } else {
            let mut buf = [0; 1024];
            let n = p.token(&mut buf, flags & RE != 0)?;
            if n == 0 && !modifier {
                return None;
            }
            self.term(flags, &buf[..n], p.quoted)?
        };
        if neg {
            self.push(Node {
                op: Op::Not,
                a: idx,
                ..EMPTY
            })
        } else {
            Some(idx)
        }
    }
    fn term(&mut self, mut flags: u8, raw: &[u8], quoted: bool) -> Option<usize> {
        let mut k = 0;
        let mut text = raw;
        if quoted {
            flags |= LITERAL
        }
        if !quoted && flags & RE == 0 {
            if let Some(i) = raw.iter().position(|&c| c == 58) {
                k = match &raw[..i] {
                    b"ext" => 1,
                    b"size" => 2,
                    b"dm" | b"datemodified" | b"date" => 3,
                    b"depth" | b"parents" => 4,
                    b"childcount" => 5,
                    b"childfilecount" => 6,
                    b"childfoldercount" => 7,
                    b"empty" => 8,
                    b"parent" => 9,
                    b"contenttype" => 10,
                    _ => 0,
                };
                if k != 0 {
                    text = &raw[i + 1..]
                }
            }
        }
        let a = self.used;
        let mut buf = [0; 1024];
        let n = fold(text, &mut buf, flags & CASE != 0);
        let b = a + n;
        self.text.get_mut(a..b)?.copy_from_slice(&buf[..n]);
        self.used = b;
        let mut node = Node {
            flags,
            kind: k,
            a,
            b,
            ..EMPTY
        };
        if (2..=7).contains(&k) {
            (node.lo, node.hi) = range(&buf[..n], k, self.now)?
        }
        if flags & RE != 0 {
            node.re = self.count;
            if !self.rx.get_mut(self.count)?.compile(&buf[..n]) {
                return None;
            }
            self.count += 1
        }
        self.push(node)
    }
    pub fn matches(&self, d: &[u8], n: &[u8], folder: bool, bytes: u64, modified: i64) -> bool {
        self.n == 0 || self.eval(self.root, d, n, folder, bytes, modified)
    }
    fn eval(&self, i: usize, d: &[u8], n: &[u8], folder: bool, bytes: u64, modified: i64) -> bool {
        let v = &self.nodes[i];
        let child = |j| self.eval(j, d, n, folder, bytes, modified);
        match v.op {
            Op::And => child(v.a) && child(v.b),
            Op::Or => child(v.a) || child(v.b),
            Op::Not => !child(v.a),
            Op::Term => self.check(v, d, n, folder, bytes, modified),
        }
    }
    #[inline(never)]
    fn check(&self, v: &Node, d: &[u8], n: &[u8], folder: bool, bytes: u64, modified: i64) -> bool {
        let f = v.flags;
        let case = f & CASE != 0;
        let term = &self.text[v.a..v.b];
        if (f & FILE != 0 && folder) || (f & DIR != 0 && !folder) {
            return false;
        }
        let test = |x: i128| v.lo <= x && x <= v.hi;
        match v.kind {
            1 => {
                if term.is_empty() {
                    return !folder
                        && n.iter()
                            .rposition(|&c| c == 46)
                            .is_none_or(|i| i == 0 || i + 1 == n.len());
                }
                return !folder
                    && n.iter().rposition(|&c| c == 46).is_some_and(|i| {
                        term.split(|c| matches!(c, 44 | 59)).any(|e| {
                            !e.is_empty()
                                && if case {
                                    e == &n[i + 1..]
                                } else {
                                    e.eq_ignore_ascii_case(&n[i + 1..])
                                }
                        })
                    });
            }
            2 => return !folder && test(bytes as i128),
            3 => return test(modified as i128),
            4 => return test(d.iter().filter(|&&c| c == 47).count().saturating_sub(1) as i128),
            5..=8 => {
                if !folder {
                    return v.kind == 8 && bytes == 0;
                }
                let Some((files, dirs)) = counts(d, n) else {
                    return false;
                };
                return match v.kind {
                    5 => test(files + dirs),
                    6 => test(files),
                    7 => test(dirs),
                    _ => files + dirs == 0,
                };
            }
            10 => return contains(mime::get(n, folder), term),
            _ => (),
        }
        let mut buf = [0; 4096];
        if v.kind == 9 {
            let l = fold(d, &mut buf, case);
            return trim(&buf[..l]) == trim(term);
        }
        let mut len = if f & PATH != 0 {
            fold(d, &mut buf, case)
        } else {
            0
        };
        len += fold(n, &mut buf[len..], case);
        let text = &buf[..len];
        if f & RE != 0 {
            return self.rx[v.re].matches(text);
        }
        if f & EXACT != 0 {
            return text == term;
        }
        if f & LITERAL != 0 {
            return term.is_empty() || text.windows(term.len()).any(|v| v == term);
        }
        contains(text, term)
    }
}
fn trim(s: &[u8]) -> &[u8] {
    s.strip_suffix(b"/").unwrap_or(s)
}
fn counts(d: &[u8], n: &[u8]) -> Option<(i128, i128)> {
    let mut path = [0; 4096];
    path[..d.len()].copy_from_slice(d);
    put(&mut path[d.len()..], n);
    let fd = sys(2, p(&path), 0xb0000, 0);
    if fd < 0 {
        return None;
    }
    let fd = fd as usize;
    let (mut files, mut dirs) = (0, 0);
    let mut buf = [0; 2048];
    loop {
        let len = sys(217, fd, buf.as_mut_ptr() as usize, buf.len());
        if len <= 0 {
            sys(3, fd, 0, 0);
            return (len == 0).then_some((files, dirs));
        }
        let mut i = 0;
        while i < len as usize {
            let r = &buf[i..len as usize];
            i += word(r, 16);
            let name = z(&r[19..]);
            if name == b"." || name == b".." {
                continue;
            }
            if r[18] == 4 {
                dirs += 1
            } else {
                files += 1
            }
        }
    }
}
