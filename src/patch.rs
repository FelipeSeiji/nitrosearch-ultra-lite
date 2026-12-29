use super::*;
impl Index {
    pub fn written(&self) -> usize {
        sys(8, self.fd, 0, 1) as usize + self.at
    }
    fn cursor(&self) -> usize {
        sys(8, self.fd, 0, 1) as usize - (self.end - self.at)
    }
}
impl Search {
    // File-only notifications: rescan the direct files of the affected directory.
    // Copy the rest of the index without reopening unrelated directories.
    pub fn patch(&mut self, old: &mut Index, new: &mut Index) -> bool {
        old.rewind(false);
        new.rewind(true);
        let mut base = self.root;
        let mut mark = None;
        let mut changed = false;
        let mut next = 0;
        self.total = 0;
        let mut start = true;
        loop {
            if start {
                start = false;
                if next < self.watch.count && old.cursor() == self.watch.offsets[next] {
                    self.watch.offsets[next] = new.written();
                    if self.watch.ids[next] == self.watch.dirty {
                        self.path[base] = 0;
                        let fd = sys(2, p(&self.path), 0xb0000, 0);
                        if fd < 0 {
                            return false;
                        }
                        self.shallow = true;
                        self.walk(fd as usize, 0, base, new);
                        self.shallow = false;
                        sys(3, fd as usize, 0, 0);
                        mark = Some(base);
                        changed = true;
                    }
                    next += 1
                }
            }
            let Some(n) = old.byte() else { break };
            if n == 0 {
                if mark == Some(base) {
                    mark = None
                }
                base = self.path[..base - 1]
                    .iter()
                    .rposition(|&v| v == 47)
                    .unwrap()
                    + 1;
                new.add(&[0]);
                continue;
            }
            let mut rec = [0; 273];
            rec[0] = n;
            for b in &mut rec[1..18 + n as usize] {
                *b = old.byte().unwrap()
            }
            if rec[1] != 1 && mark == Some(base) {
                continue;
            }
            new.add(&rec[..18 + n as usize]);
            self.total += 1;
            if rec[1] == 1 {
                put(&mut self.path[base..], &rec[18..18 + n as usize]);
                base += n as usize;
                self.path[base] = 47;
                base += 1;
                start = true
            }
        }
        new.flush();
        changed && next == self.watch.count
    }
}
