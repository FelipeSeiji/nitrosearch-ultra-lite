use super::*;
pub struct Selection {
    pub all: bool,
    pub range: (usize, usize),
    pub explicit: bool,
    n: usize,
    exceptions: [usize; 512],
}
impl Selection {
    pub const fn new() -> Self {
        Self {
            all: false,
            range: (0, 0),
            explicit: false,
            n: 0,
            exceptions: [0; 512],
        }
    }
    pub fn set(&mut self, all: bool) {
        self.range = (0, 0);
        self.all = all;
        self.explicit = true;
        self.n = 0
    }
    pub fn has(&self, i: usize) -> bool {
        self.all
            ^ (self.range.0..self.range.1).contains(&i)
            ^ self.exceptions[..self.n].contains(&i)
    }
    pub fn toggle(&mut self, i: usize) {
        if let Some(j) = self.exceptions[..self.n].iter().position(|&k| i == k) {
            self.n -= 1;
            self.exceptions[j] = self.exceptions[self.n]
        } else if self.n < self.exceptions.len() {
            self.exceptions[self.n] = i;
            self.n += 1
        }
    }
    pub fn count(&self, n: usize) -> usize {
        let (a, b) = self.range;
        let mut k = b.min(n) - a.min(n);
        for &i in &self.exceptions[..self.n] {
            if i < n {
                if (a..b).contains(&i) {
                    k -= 1
                } else {
                    k += 1
                }
            }
        }
        if self.all {
            n - k
        } else {
            k
        }
    }
}
pub struct Clip {
    atoms: [u32; 5],
    buf: [u8; 65536],
    used: usize,
    pub bad: bool,
    pub cut: bool,
    pub collecting: bool,
    pub text: bool,
}
impl Clip {
    pub const fn new() -> Self {
        Self {
            atoms: [0; 5],
            buf: [0; 65536],
            used: 0,
            bad: false,
            cut: false,
            collecting: false,
            text: false,
        }
    }
    pub fn init(&mut self, x: &mut X) {
        for (a, name) in self.atoms.iter_mut().zip([
            b"CLIPBOARD".as_slice(),
            b"TARGETS",
            b"UTF8_STRING",
            b"text/uri-list",
            b"x-special/gnome-copied-files",
        ]) {
            x.request(16, &[name.len() as u32], name);
            x.flush();
            let mut reply = [0; 32];
            exact(x.fd, &mut reply);
            if reply[0] != 1 {
                quit(1)
            }
            *a = long(&reply, 8)
        }
    }
    pub fn begin(&mut self, action: usize) {
        self.collecting = true;
        self.cut = action == 11;
        self.text = action == 12;
        self.used = 0;
        self.bad = false
    }
    pub fn add(&mut self, d: &[u8], n: &[u8]) {
        if self.bad {
            return;
        }
        if self.used + d.len() + n.len() + 1 > self.buf.len() {
            self.bad = true;
            return;
        }
        if self.used > 0 {
            self.buf[self.used] = 0;
            self.used += 1
        }
        for a in [d, n] {
            self.buf[self.used..self.used + a.len()].copy_from_slice(a);
            self.used += a.len()
        }
    }
    pub fn own(&mut self, x: &mut X) {
        self.collecting = false;
        if self.used > 0 && !self.bad {
            x.request(22, &[x.w, self.atoms[0], 0], &[])
        }
    }
    pub fn respond(&self, x: &mut X, ev: &[u8]) {
        let win = long(ev, 12);
        let target = long(ev, 20);
        let mut prop = long(ev, 24);
        if prop == 0 {
            prop = target
        }
        let [clip, targets, utf, uri, gnome] = self.atoms;
        if target == targets {
            let data = [targets, utf, uri, gnome];
            let count = if self.text { 2 } else { 4 };
            let mut b = [0; 16];
            for (i, a) in data.iter().enumerate() {
                b[i * 4..i * 4 + 4].copy_from_slice(&a.to_le_bytes())
            }
            x.request(18, &[win, prop, 4, 32, count as u32], &b[..count * 4])
        } else if target == utf || (!self.text && (target == gnome || target == uri)) {
            let mut b = [0; 440];
            let mut used = 0;
            let mut mode = 0;
            let mut append = |s: &[u8]| {
                for &v in s {
                    b[used] = v;
                    used += 1;
                    if used == b.len() {
                        x.request(18 | mode, &[win, prop, target, 8, used as u32], &b);
                        used = 0;
                        mode = 2 << 8
                    }
                }
            };
            if target == gnome {
                append(if self.cut { b"cut\n" } else { b"copy\n" })
            }
            for (i, path) in self.buf[..self.used].split(|&c| c == 0).enumerate() {
                if i > 0 {
                    append(if target == uri { b"\r\n" } else { b"\n" })
                }
                if target == utf {
                    append(path);
                    continue;
                }
                append(b"file://");
                let hex = b"0123456789ABCDEF";
                for &c in path {
                    if c.is_ascii_alphanumeric() || b"/._-~".contains(&c) {
                        append(&[c])
                    } else {
                        append(&[37, hex[c as usize / 16], hex[c as usize % 16]])
                    }
                }
            }
            if target == uri {
                append(b"\r\n")
            }
            x.request(18 | mode, &[win, prop, target, 8, used as u32], &b[..used])
        } else {
            prop = 0
        }
        x.request(
            25,
            &[win, 0, 31, long(ev, 4), win, clip, target, prop, 0, 0],
            &[],
        );
        x.flush()
    }
}
