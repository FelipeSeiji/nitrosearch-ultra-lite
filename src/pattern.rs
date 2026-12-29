// Bounded Thompson automaton. Epsilon closure visits each state at most once per byte.
#[derive(Clone, Copy)]
enum Op {
    End,
    Jump,
    Split(u16),
    Begin,
    Finish,
    Byte(u8),
    Any,
    Class([u64; 4]),
}
#[derive(Clone, Copy)]
struct Node {
    op: Op,
    next: u16,
}
const MAX: usize = 384;
pub struct Pattern {
    nodes: [Node; MAX],
    n: usize,
    root: u16,
}
#[derive(Default)]
struct Edge {
    start: u16,
    end: u16,
}
struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}
impl Parser<'_> {
    fn decimal(&mut self) -> Option<usize> {
        let i = self.i;
        let mut n = 0;
        while self.peek().is_ascii_digit() {
            n = n * 10 + (self.take()? - 48) as usize;
            if n > MAX {
                return None;
            }
        }
        (i != self.i).then_some(n)
    }
    fn take(&mut self) -> Option<u8> {
        let b = *self.s.get(self.i)?;
        self.i += 1;
        Some(b)
    }
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or_default()
    }
    fn class(&mut self) -> Option<Op> {
        let inv = self.peek() == 94;
        if inv {
            self.i += 1
        }
        let mut set = [0u64; 4];
        let mut any = false;
        while self.peek() != 93 {
            let mut a = self.take()?;
            if a == 92 {
                a = self.take()?
            }
            let mut b = a;
            if self.peek() == 45 && self.s.get(self.i + 1) != Some(&93) {
                self.i += 1;
                b = self.take()?;
                if b == 92 {
                    b = self.take()?
                }
            }
            if b < a {
                return None;
            }
            for c in a..=b {
                set[c as usize / 64] |= 1u64 << (c % 64)
            }
            any = true
        }
        self.i += 1;
        if inv {
            for v in &mut set {
                *v = !*v
            }
        }
        any.then_some(Op::Class(set))
    }
    fn atom(&mut self) -> Option<Op> {
        Some(match self.take()? {
            b'.' => Op::Any,
            b'^' => Op::Begin,
            b'$' => Op::Finish,
            b'[' => self.class()?,
            b'\\' => match self.take()? {
                b'd' => Op::Class([0x3ff000000000000, 0, 0, 0]),
                b's' => Op::Class([0x100003e00, 0, 0, 0]),
                b'w' => Op::Class([0x3ff000000000000, 0x07fffffe87fffffe, 0, 0]),
                c => Op::Byte(c),
            },
            b'*' | b'+' | b'?' | b'{' | b'}' => return None,
            c => Op::Byte(c),
        })
    }
}
impl Pattern {
    pub const fn new() -> Self {
        Self {
            nodes: [Node {
                op: Op::End,
                next: 0,
            }; MAX],
            n: 0,
            root: 0,
        }
    }
    fn push(&mut self, op: Op, next: u16) -> Option<u16> {
        let i = self.n;
        *self.nodes.get_mut(i)? = Node { op, next };
        self.n += 1;
        Some(i as u16)
    }
    fn parse(&mut self, p: &mut Parser, depth: usize) -> Option<Edge> {
        if depth > 20 {
            return None;
        }
        let mut left: Option<Edge> = None;
        loop {
            let mut seq: Option<Edge> = None;
            while !matches!(p.peek(), 0 | 41 | 124) {
                let first = self.n;
                let mut part = if p.peek() == 40 {
                    p.i += 1;
                    let e = self.parse(p, depth + 1)?;
                    if p.take()? != 41 {
                        return None;
                    }
                    e
                } else {
                    let i = self.push(p.atom()?, 0)?;
                    Edge { start: i, end: i }
                };
                let q = p.peek();
                if q == 123 {
                    p.i += 1;
                    let min = p.decimal()?;
                    let max = if p.peek() == 44 {
                        p.i += 1;
                        if p.peek() == 125 {
                            None
                        } else {
                            Some(p.decimal()?)
                        }
                    } else {
                        Some(min)
                    };
                    if p.take()? != 125 || max.is_some_and(|m| m < min) {
                        return None;
                    }
                    let last = self.n;
                    let begin = self.push(Op::Jump, 0)?;
                    let mut tail = begin;
                    // Keep a pristine template while connecting the copies.
                    for k in 0..max.unwrap_or(min + 1) {
                        let delta = (self.n - first) as u16;
                        for j in first..last {
                            let mut v = self.nodes[j];
                            if v.next != 0 {
                                v.next += delta
                            }
                            if let Op::Split(ref mut dest) = v.op {
                                *dest += delta
                            }
                            self.push(v.op, v.next)?;
                        }
                        let start = part.start + delta;
                        let end = part.end + delta;
                        if k < min {
                            self.nodes[tail as usize].next = start;
                            tail = end
                        } else {
                            let exit = self.push(Op::Jump, 0)?;
                            let branch = self.push(Op::Split(start), exit)?;
                            self.nodes[tail as usize].next = branch;
                            self.nodes[end as usize].next =
                                if max.is_none() { branch } else { exit };
                            tail = exit
                        }
                    }
                    part = Edge {
                        start: begin,
                        end: tail,
                    };
                } else if matches!(q, 42 | 43 | 63) {
                    p.i += 1;
                    let join = self.push(Op::Jump, 0)?;
                    let branch = self.push(Op::Split(part.start), join)?;
                    self.nodes[part.end as usize].next = if q == 63 { join } else { branch };
                    if q != 43 {
                        part.start = branch
                    }
                    part.end = join;
                }
                if let Some(prev) = seq {
                    self.nodes[prev.end as usize].next = part.start;
                    part.start = prev.start
                }
                seq = Some(part)
            }
            let mut cur = seq?;
            if let Some(a) = left {
                let end = self.push(Op::Jump, 0)?;
                self.nodes[a.end as usize].next = end;
                self.nodes[cur.end as usize].next = end;
                cur = Edge {
                    start: self.push(Op::Split(a.start), cur.start)?,
                    end,
                }
            }
            left = Some(cur);
            if p.peek() != 124 {
                break;
            }
            p.i += 1;
        }
        left
    }
    pub fn compile(&mut self, s: &[u8]) -> bool {
        self.n = 1;
        self.root = 0;
        if s.is_empty() {
            return true;
        }
        let mut p = Parser { s, i: 0 };
        if let Some(edge) = self.parse(&mut p, 0) {
            self.root = edge.start;
            p.i == s.len()
        } else {
            false
        }
    }
    pub fn matches(&self, s: &[u8]) -> bool {
        let mut seen = [0u16; MAX];
        let mut cur = [0u16; MAX];
        let mut next = [0u16; MAX];
        let mut n = 0;
        for pos in 0..=s.len() {
            let mark = pos as u16 + 1;
            let mut i = 0;
            let mut m = 0;
            if seen[self.root as usize] != mark {
                cur[n] = self.root;
                n += 1;
                seen[self.root as usize] = mark
            }
            while i < n {
                let id = cur[i] as usize;
                i += 1;
                let Node { op, next: dst } = self.nodes[id];
                let mut enqueue = |k: u16| {
                    if seen[k as usize] != mark {
                        seen[k as usize] = mark;
                        cur[n] = k;
                        n += 1;
                    }
                };
                match op {
                    Op::End => return true,
                    Op::Jump => enqueue(dst),
                    Op::Split(b) => {
                        enqueue(dst);
                        enqueue(b)
                    }
                    Op::Begin => {
                        if pos == 0 {
                            enqueue(dst)
                        }
                    }
                    Op::Finish => {
                        if pos == s.len() {
                            enqueue(dst)
                        }
                    }
                    _ => {
                        if let Some(&c) = s.get(pos) {
                            let ok = match op {
                                Op::Byte(v) => v == c,
                                Op::Any => true,
                                Op::Class(set) => set[c as usize / 64] & (1u64 << (c % 64)) != 0,
                                _ => false,
                            };
                            if ok {
                                next[m] = dst;
                                m += 1
                            }
                        }
                    }
                }
            }
            n = 0;
            for &k in &next[..m] {
                if seen[k as usize] != mark + 1 {
                    seen[k as usize] = mark + 1;
                    cur[n] = k;
                    n += 1
                }
            }
        }
        false
    }
}
