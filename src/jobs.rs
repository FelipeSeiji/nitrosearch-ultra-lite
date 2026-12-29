// Short-lived workers share only open file descriptions. The UI owns the active
// snapshot, and switches to the replacement only after a successful exit.
use super::*;
pub fn temp() -> usize {
    let f = sys(2, p(b"/var/tmp\0"), 0x490002, 0o600);
    if f < 0 {
        die(b"Sem espaco temporario em /var/tmp\n")
    }
    f as usize
}
pub fn index(fd: usize) -> Index {
    Index {
        fd,
        at: 0,
        end: 0,
        buf: [0; 4096],
    }
}
fn close(f: usize) {
    sys(3, f, 0, 0);
}
fn rewind(f: usize) {
    sys(8, f, 0, 0);
}
pub struct Job {
    pid: usize,
    pub signal: isize,
    data: usize,
    pub out: usize,
}
impl Job {
    pub fn new() -> Self {
        Self {
            pid: 0,
            signal: -1,
            data: 0,
            out: 0,
        }
    }
    pub fn busy(&self) -> bool {
        self.pid != 0
    }
    fn spawn(&mut self) -> bool {
        self.cancel();
        self.out = temp();
        self.data = temp();
        let mut fds = [0i32; 2];
        if sys(293, fds.as_mut_ptr() as usize, 0x80000, 0) != 0 {
            die(b"Falha no canal local\n")
        }
        let parent = sys(39, 0, 0, 0);
        let pid = sys(57, 0, 0, 0);
        if pid < 0 {
            die(b"Falha no processo de trabalho\n")
        }
        if pid == 0 {
            close(fds[0] as usize);
            sys(157, 1, 9, 0);
            if sys(110, 0, 0, 0) != parent {
                quit(1)
            }
            return true;
        }
        close(fds[1] as usize);
        self.signal = fds[0] as isize;
        self.pid = pid as usize;
        false
    }
    fn reap(&mut self) -> bool {
        let mut status = 0i32;
        let r = sys(61, self.pid, addr_of_mut!(status) as usize, 0);
        close(self.signal as usize);
        self.signal = -1;
        self.pid = 0;
        rewind(self.data);
        rewind(self.out);
        r > 0 && status == 0
    }
    fn clear(&mut self) {
        close(self.data);
        close(self.out)
    }
    pub fn cancel(&mut self) {
        if self.busy() {
            sys(62, self.pid, 9, 0);
            self.reap();
            self.clear()
        }
    }
    pub fn scan(&mut self, s: &mut Search, old: &mut Index, monitor: bool, patch: bool) {
        self.cancel();
        let delta = monitor
            && patch
            && !s.onefs
            && s.exclude[0] == 0
            && s.watch.can_patch()
            && s.extra[0] == 0;
        if !delta {
            s.watch.reset(monitor)
        }
        s.watch.due = 0;
        if self.spawn() {
            let mut idx = index(self.out);
            if !delta || !s.patch(old, &mut idx) {
                s.build(&mut idx)
            }
            for n in [s.total, s.errors, s.watch.count, s.watch.partial as usize] {
                send(self.data, &n.to_ne_bytes())
            }
            for i in 0..s.watch.count {
                send(self.data, &s.watch.ids[i].to_ne_bytes());
                send(self.data, &s.watch.offsets[i].to_ne_bytes())
            }
            quit(0)
        }
    }
    fn num(&self) -> usize {
        let mut b = [0; 8];
        exact(self.data, &mut b);
        usize::from_ne_bytes(b)
    }
    pub fn scanned(&mut self, s: &mut Search, idx: &mut Index) -> bool {
        let ok = self.reap();
        if ok {
            s.total = self.num();
            s.errors = self.num();
            s.watch.count = self.num();
            s.watch.partial = self.num() != 0;
            for i in 0..s.watch.count {
                s.watch.ids[i] = self.num();
                s.watch.offsets[i] = self.num()
            }
            s.watch.dirty = 0;
            s.watch.full = false;
            core::mem::swap(&mut idx.fd, &mut self.out);
            idx.rewind(false);
        }
        self.clear();
        ok
    }
    pub fn search(&mut self, s: &mut Search, idx: &mut Index, part: u8) {
        if self.spawn() {
            // Each process gets an independent read cursor for the immutable snapshot.
            let mut file = [0; 64];
            put(&mut file, b"/proc/self/fd/");
            let mut tmp = [0; 16];
            put(&mut file[14..], number(idx.fd, &mut tmp));
            let fd = sys(2, p(&file), 0, 0);
            if fd < 0 {
                quit(1)
            }
            let mut source = index(fd as usize);
            s.part = part;
            unsafe { (*addr_of_mut!(order::SORT)).fresh_worker() }
            s.results(&mut source, 0, true);
            if s.sort != 0 {
                unsafe { (&mut *addr_of_mut!(order::SORT)).export(self.out) }
            }
            send(self.data, &s.hits.to_ne_bytes());
            for i in 0..s.hits.min(PAGE) {
                let row = z(&s.rows[s.offsets[i]..s.offsets[i + 1]]);
                send(self.data, &row.len().to_ne_bytes());
                send(self.data, row);
                send(self.data, &[s.types[i]]);
                send(self.data, &s.sizes[i].to_ne_bytes());
                send(self.data, &s.times[i].to_ne_bytes())
            }
            quit(0)
        }
    }
    pub fn results(&mut self, s: &mut Search, append: bool) -> bool {
        let ok = self.reap();
        if ok {
            let n = self.num();
            if !append {
                s.top = 0;
                s.hits = 0
            }
            if s.sort != 0 {
                unsafe { (&mut *addr_of_mut!(order::SORT)).import(&mut self.out) }
            }
            for i in s.hits..(s.hits + n).min(PAGE) {
                let len = self.num();
                let off = s.offsets[i];
                exact(self.data, &mut s.rows[off..off + len]);
                s.rows[off + len] = 0;
                s.offsets[i + 1] = off + len + 1;
                exact(self.data, &mut s.types[i..=i]);
                s.sizes[i] = self.num() as u64;
                s.times[i] = self.num() as i64
            }
            s.hits += n
        }
        self.clear();
        ok
    }
}
