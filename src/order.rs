// External merge sort. Batches and four streams are reused regardless of result count.
use super::*;
use core::cmp::Ordering;
const B: usize = 96 * 1024;
const CAP: usize = 1024;
const LEN: usize = 4118;
const fn stream() -> Index {
    Index {
        fd: 0,
        buf: [0; 4096],
        at: 0,
        end: 0,
    }
}
impl Index {
    pub fn rewind(&mut self, clear: bool) {
        if self.fd == usize::MAX {
            let f = sys(2, p(b"/var/tmp\0"), 0x490002, 0o600);
            if f < 0 {
                die(b"Sem arquivo temporario\n")
            }
            self.fd = f as usize;
        }
        if clear && sys(77, self.fd, 0, 0) != 0 {
            die(b"Falha na ordenacao\n")
        }
        self.at = 0;
        self.end = 0;
        sys(8, self.fd, 0, 0);
    }
    fn record(&mut self, out: &mut [u8]) -> usize {
        let Some(a) = self.byte() else { return 0 };
        let len = a as usize + 256 * self.byte().unwrap() as usize;
        if len == 0 {
            return 0;
        }
        out[..2].copy_from_slice(&(len as u16).to_le_bytes());
        let mut i = 2;
        while i < len {
            if self.at == self.end {
                out[i] = self.byte().unwrap();
                i += 1;
                continue;
            }
            let n = (len - i).min(self.end - self.at);
            out[i..i + n].copy_from_slice(&self.buf[self.at..self.at + n]);
            self.at += n;
            i += n
        }
        len
    }
}
fn parts(a: &[u8]) -> (&[u8], &[u8]) {
    let pos = word(a, 19);
    (&a[21..21 + pos], &a[21 + pos..word(a, 0)])
}
fn bytes(a: &[u8]) -> u64 {
    u64::from_le_bytes(a[3..11].try_into().unwrap())
}
fn time(a: &[u8]) -> i64 {
    i64::from_le_bytes(a[11..19].try_into().unwrap())
}
fn ext(n: &[u8]) -> &[u8] {
    n.iter()
        .rposition(|&x| x == 46)
        .map(|i| &n[i + 1..])
        .unwrap_or(b"")
}
fn compare(a: &[u8], b: &[u8], key: i8) -> Ordering {
    let (d, n) = parts(a);
    let (e, m) = parts(b);
    let result = match key.abs() {
        2 => d.cmp(e),
        3 => bytes(a).cmp(&bytes(b)),
        4 => time(a).cmp(&time(b)),
        6 => super::mime::get(n, a[2] == 1).cmp(super::mime::get(m, b[2] == 1)),
        5 => ext(n).cmp(ext(m)),
        _ => Ordering::Equal,
    }
    .then_with(|| {
        n.iter()
            .map(u8::to_ascii_lowercase)
            .cmp(m.iter().map(u8::to_ascii_lowercase))
    })
    .then_with(|| n.cmp(m))
    .then_with(|| d.cmp(e));
    if key < 0 {
        result.reverse()
    } else {
        result
    }
}
pub struct Sort {
    buf: [u8; B],
    pos: [u32; CAP],
    used: usize,
    n: usize,
    files: [Index; 4],
    runs: usize,
    src: usize,
    key: i8,
    initialized: bool,
}
pub static mut SORT: Sort = Sort {
    buf: [0; B],
    pos: [0; CAP],
    used: 0,
    n: 0,
    files: [stream(), stream(), stream(), stream()],
    runs: 0,
    src: 0,
    key: 0,
    initialized: false,
};
impl Sort {
    pub fn start(&mut self, key: i8) {
        if !self.initialized {
            for f in &mut self.files {
                f.fd = usize::MAX
            }
            self.initialized = true
        }
        self.key = key;
        self.runs = 0;
        self.src = 0;
        self.used = 0;
        self.n = 0;
        for f in &mut self.files {
            f.rewind(true)
        }
    }
    pub fn add(&mut self, dir: &[u8], name: &[u8], kind: u8, size: u64, mt: i64) {
        let len = 21 + dir.len() + name.len();
        if self.used + len > B || self.n == CAP {
            self.batch()
        }
        let b = &mut self.buf[self.used..self.used + len];
        b[..2].copy_from_slice(&(len as u16).to_le_bytes());
        b[2] = kind;
        b[3..11].copy_from_slice(&size.to_le_bytes());
        b[11..19].copy_from_slice(&mt.to_le_bytes());
        b[19..21].copy_from_slice(&(dir.len() as u16).to_le_bytes());
        b[21..21 + dir.len()].copy_from_slice(dir);
        b[21 + dir.len()..].copy_from_slice(name);
        self.pos[self.n] = self.used as u32;
        self.n += 1;
        self.used += len
    }
    fn batch(&mut self) {
        if self.n == 0 {
            return;
        }
        self.pos[..self.n].sort_unstable_by(|&a, &b| {
            compare(&self.buf[a as usize..], &self.buf[b as usize..], self.key)
        });
        let dest = &mut self.files[self.runs % 2];
        for &i in &self.pos[..self.n] {
            let r = &self.buf[i as usize..];
            dest.add(&r[..word(r, 0)])
        }
        dest.add(&[0, 0]);
        self.runs += 1;
        self.used = 0;
        self.n = 0
    }
    pub fn finish(&mut self) {
        self.batch();
        let mut a = [0; LEN];
        let mut b = [0; LEN];
        loop {
            let src = self.src;
            let dst = 2 - src;
            for f in &mut self.files[src..src + 2] {
                f.flush();
                f.rewind(false)
            }
            if self.runs <= 1 {
                break;
            }
            for f in &mut self.files[dst..dst + 2] {
                f.rewind(true)
            }
            self.runs = self.runs.div_ceil(2);
            for r in 0..self.runs {
                let mut i = self.files[src].record(&mut a);
                let mut j = self.files[src + 1].record(&mut b);
                while i != 0 || j != 0 {
                    if j == 0 || (i != 0 && compare(&a, &b, self.key) != Ordering::Greater) {
                        self.files[dst + r % 2].add(&a[..i]);
                        i = self.files[src].record(&mut a)
                    } else {
                        self.files[dst + r % 2].add(&b[..j]);
                        j = self.files[src + 1].record(&mut b)
                    }
                }
                self.files[dst + r % 2].add(&[0, 0])
            }
            self.src = dst;
        }
        for i in 0..4 {
            if i != self.src {
                self.files[i].rewind(true)
            }
        }
    }
    pub fn page(&mut self, s: &mut Search, top: usize) {
        let f = &mut self.files[self.src];
        f.rewind(false);
        let mut a = [0; LEN];
        s.top = top;
        for i in 0..if s.cli || s.clip.collecting {
            s.hits
        } else {
            s.hits.min(top + PAGE)
        } {
            if f.record(&mut a) == 0 {
                break;
            }
            if i >= top || s.clip.collecting {
                let (d, n) = parts(&a);
                s.display(i, d, n, a[2], bytes(&a), time(&a))
            }
        }
    }
}
impl Sort {
    pub fn fresh_worker(&mut self) {
        self.initialized = false
    }
    pub fn export(&mut self, to: usize) {
        let f = &mut self.files[self.src];
        f.rewind(false);
        loop {
            let n = call(40, to, f.fd, 0, 1 << 24, 0);
            if n == 0 {
                break;
            }
            if n < 0 {
                quit(1)
            }
        }
    }
    pub fn import(&mut self, fd: &mut usize) {
        if !self.initialized {
            self.start(1)
        }
        core::mem::swap(&mut self.files[self.src].fd, fd);
    }
}
