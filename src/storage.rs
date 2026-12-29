use super::*;
const CACHE: &[u8] = b".nitrosearch-index-v5";
pub fn path(home: &[u8]) -> [u8; 4096] {
    let mut out = [0; 4096];
    let home = z(home);
    if home.starts_with(b"/") && home.len() + CACHE.len() + 48 < out.len() {
        put(&mut out, home);
        put(&mut out[home.len()..], b"/.cache/");
        put(&mut out[home.len() + 8..], CACHE);
    }
    out
}
fn transfer(from: usize, to: usize, len: usize) -> bool {
    let mut left = len;
    while left != 0 {
        let n = call(40, to, from, 0, left.min(1048576), 0);
        if n <= 0 {
            return false;
        }
        left -= n as usize
    }
    true
}
fn header(s: &Search, len: u64) -> [u8; 32] {
    let mut h = [0; 32];
    h[..6].copy_from_slice(b"NITRO5");
    h[6] = s.hidden as u8;
    h[8..16].copy_from_slice(&len.to_le_bytes());
    h[16..24].copy_from_slice(&s.total.to_le_bytes());
    h[24..].copy_from_slice(&s.errors.to_le_bytes());
    h
}
fn write_all(fd: usize, mut data: &[u8]) -> bool {
    while !data.is_empty() {
        let n = sys(1, fd, p(data), data.len());
        if n <= 0 {
            return false;
        }
        data = &data[n as usize..]
    }
    true
}
pub fn save(path: &[u8], s: &Search, index: &mut Index) -> bool {
    if path[0] == 0 {
        return false;
    }
    let mut parent = [0; 4096];
    let n = z(path).len() - CACHE.len();
    put(&mut parent, &path[..n]);
    sys(83, p(&parent), 0o700, 0);
    let existing = sys(2, p(path), 0xa0800, 0);
    if existing >= 0 {
        let mut magic = [0; 6];
        let ours = read(existing as usize, &mut magic) == 6 && &magic == b"NITRO5";
        sys(3, existing as usize, 0, 0);
        if !ours {
            return false;
        }
    } else if existing != -2 {
        return false;
    }
    let mut tmp = [0; 4096];
    let mut digits = [0; 16];
    let n = z(path).len();
    put(&mut tmp, z(path));
    tmp[n] = 46;
    put(
        &mut tmp[n + 1..],
        number(sys(39, 0, 0, 0) as usize, &mut digits),
    );
    let f = sys(2, p(&tmp), 0x800c1, 0o600);
    if f < 0 {
        return false;
    }
    let fd = f as usize;
    let len = sys(8, index.fd, 0, 2);
    index.rewind(false);
    let ok = len >= 0
        && write_all(fd, &header(s, len as u64))
        && write_all(fd, &s.path[..s.root])
        && transfer(index.fd, fd, len as usize);
    let ok = sys(3, fd, 0, 0) == 0 && ok;
    if ok && sys(82, p(&tmp), p(path), 0) == 0 {
        return true;
    }

    sys(87, p(&tmp), 0, 0);
    false
}
pub fn load(path: &[u8], s: &mut Search, index: &mut Index) -> bool {
    let f = sys(2, p(path), 0xa0800, 0);
    if f < 0 {
        return false;
    }
    let fd = f as usize;
    let result = read_cache(fd, s, index);
    sys(3, fd, 0, 0);
    result
}
fn read_cache(fd: usize, s: &mut Search, idx: &mut Index) -> bool {
    let mut st = [0u64; 18];
    if sys(5, fd, st.as_mut_ptr() as usize, 0) != 0
        || st[3] & 0xf03f != 0x8000
        || st[3] >> 32 != sys(102, 0, 0, 0) as u64
    {
        return false;
    }
    let mut h = [0; 32];
    let mut root = [0; 4096];
    if read(fd, &mut h) != 32
        || h[..7] != header(s, 0)[..7]
        || read(fd, &mut root[..s.root]) != s.root as isize
        || root[..s.root] != s.path[..s.root]
    {
        return false;
    }
    let len = usize::from_le_bytes(h[8..16].try_into().unwrap());
    if len > st[6] as usize || len + 32 + s.root != st[6] as usize || !transfer(fd, idx.fd, len) {
        return false;
    }
    // Verify structure before accepting paths from disk.
    idx.rewind(false);
    let mut bases = [0; 130];
    let mut depth = 0;
    let mut total = 0;
    let mut base = s.root;
    while let Some(n) = idx.byte() {
        if n == 0 {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            base = bases[depth];
            continue;
        }
        let Some(k @ 1..=6) = idx.byte() else {
            return false;
        };
        for _ in 0..16 {
            if idx.byte().is_none() {
                return false;
            }
        }
        let mut dots = true;
        for _ in 0..n {
            match idx.byte() {
                None | Some(0 | 47) => return false,
                Some(46) => (),
                _ => dots = false,
            }
        }
        if dots && n <= 2 || base + n as usize + 1 >= 4096 {
            return false;
        }
        if k == 1 {
            if depth >= 129 {
                return false;
            }
            bases[depth] = base;
            depth += 1;
            base += 1 + n as usize
        }
        total += 1;
    }
    s.total = total;
    s.errors = usize::from_le_bytes(h[24..].try_into().unwrap());
    depth == 0 && h == header(s, len as u64)
}
pub fn now() -> usize {
    let mut t = [0usize; 2];
    sys(228, 1, t.as_mut_ptr() as usize, 0);
    t[0] * 1000 + t[1] / 1000000
}
pub struct Watch {
    pub ids: [usize; 512],
    pub offsets: [usize; 512],
    pub dirty: usize,
    pub full: bool,
    pub fan: bool,
    pub fd: isize,
    pub count: usize,
    pub partial: bool,
    pub due: usize,
}
impl Watch {
    pub const fn new() -> Self {
        Self {
            ids: [0; 512],
            offsets: [0; 512],
            dirty: 0,
            full: false,
            fan: false,
            fd: -1,
            count: 0,
            partial: false,
            due: 0,
        }
    }
    pub fn reset(&mut self, enabled: bool) {
        if self.fd >= 0 {
            sys(3, self.fd as usize, 0, 0);
        }
        let want_fan = self.fan;
        *self = Self::new();
        if enabled {
            if want_fan {
                self.fd = sys(300, 0x1 | 0x2 | 0x200 | 0x400 | 0x800, 0x80000, 0);
                self.fan = self.fd >= 0;
                if self.fan
                    && call(
                        301,
                        self.fd as usize,
                        1,
                        0x08000fcc,
                        (-100isize) as usize,
                        p(b".\0"),
                    ) < 0
                {
                    sys(3, self.fd as usize, 0, 0);
                    self.fan = false
                }
            }
            if !self.fan {
                self.fd = sys(294, 0x80800, 0, 0);
            }
            self.partial = self.fd < 0
        }
    }
    pub fn add(&mut self, path: &[u8], idx: &Index) {
        if self.fd < 0 {
            return;
        }
        if self.count >= 512 {
            self.partial = true;
            return;
        }
        let id = if self.fan {
            call(
                301,
                self.fd as usize,
                1,
                0x08000fcc,
                (-100isize) as usize,
                p(path),
            )
        } else {
            sys(254, self.fd as usize, p(path), 0x01000fcc)
        };
        if id < 0 {
            self.partial = true
        } else {
            self.ids[self.count] = id as usize;
            self.offsets[self.count] = idx.written();
            self.count += 1
        }
    }
    pub fn can_patch(&self) -> bool {
        !self.full && self.dirty != 0 && !self.fan
    }
    pub fn wait(&mut self, x: usize, hidden: bool, scan: isize, job: isize) -> usize {
        loop {
            let watched = if scan >= 0 { -1 } else { self.fd };
            let mut poll = [x as isize, watched, scan, job].map(|f| f as u32 as u64 | (1 << 32));
            let now = now();
            if self.due != 0 && now >= self.due {
                return 1;
            }
            let timeout = if self.due == 0 {
                usize::MAX
            } else {
                self.due - now
            };
            let r = sys(7, poll.as_mut_ptr() as usize, 4, timeout);
            if r == 0 {
                return 1;
            }
            if r < 0 {
                if r == -4 {
                    continue;
                }
                quit(1)
            }
            if poll[2] >> 48 != 0 {
                return 2;
            }
            if poll[3] >> 48 != 0 {
                return 3;
            }
            if poll[1] >> 48 != 0 {
                let mut buf = [0u8; 4096];
                for _ in 0..32 {
                    let n = read(self.fd as usize, &mut buf);
                    if n <= 0 {
                        break;
                    }
                    if self.fan {
                        self.full = true;
                        self.due = now + 650;
                        continue;
                    }
                    let mut i = 0;
                    while i + 16 <= n as usize {
                        let len = long(&buf, i + 12) as usize;
                        let name = z(&buf[i + 16..i + 16 + len]);
                        if !ignore(name)
                            && (hidden || !name.starts_with(b"."))
                            && !(name.starts_with(b"#") && name[1..].iter().all(u8::is_ascii_digit))
                        {
                            let wd = long(&buf, i) as usize;
                            let mask = long(&buf, i + 4);
                            if mask & 0x4000cc00 != 0
                                || wd == 0xffffffff
                                || self.dirty != 0 && wd != self.dirty
                            {
                                self.full = true
                            }
                            self.dirty = wd;
                            let deadline = now + 650;
                            if self.due == 0 || deadline < self.due {
                                self.due = deadline
                            }
                        }
                        i += 16 + len;
                    }
                }
            }
            if poll[0] >> 48 != 0 {
                return 0;
            }
        }
    }
}
pub fn ignore(name: &[u8]) -> bool {
    name == CACHE
        || name
            .strip_prefix(CACHE)
            .is_some_and(|tail| tail.starts_with(b".") && tail[1..].iter().all(u8::is_ascii_digit))
}
