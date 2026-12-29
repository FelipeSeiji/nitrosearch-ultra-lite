use super::*;
impl Search {
    pub fn exclude_match(&self, n: &[u8], base: usize) -> bool {
        let mut full = [0; 4096];
        for rule in z(&self.exclude)
            .split(|&c| c == 59)
            .filter(|r| !r.is_empty())
        {
            let mut text = n;
            if rule.contains(&47) {
                full[..base].copy_from_slice(&self.path[..base]);
                full[base..base + n.len()].copy_from_slice(n);
                text = &full[..base + n.len()]
            }
            if let Some(re) = rule.strip_prefix(b"regex:") {
                if exclusion(re, text) {
                    return true;
                }
            } else if rule == text
                || ((rule.contains(&42) || rule.contains(&63)) && query::contains(text, rule))
            {
                return true;
            }
        }
        false
    }
    pub fn root_list(&mut self, idx: &mut Index) {
        let saved = self.path;
        let old = self.root;
        let list = self.extra;
        let single = self.onefs;
        for part in z(&list).split(|&b| b == 59).filter(|r| !r.is_empty()) {
            let mut it = part.split(|&b| b == 124);
            let name = it.next().unwrap();
            if !name.starts_with(b"/") {
                self.errors += 1;
                continue;
            }
            self.onefs = single;
            let mut watch = true;
            for flag in it {
                match flag {
                    b"local" => self.onefs = true,
                    b"manual" => watch = false,
                    _ => (),
                }
            }
            put(&mut self.path, name);
            let fd = sys(2, p(&self.path), 0x90000, 0);
            if fd < 0 {
                self.errors += 1;
                continue;
            }
            self.root = name.len();
            if !name.ends_with(b"/") {
                self.path[self.root] = 47;
                self.root += 1
            }
            if !self.cli {
                idx.add(&[0]);
                idx.add(&(self.root as u16).to_le_bytes());
                idx.add(&self.path[..self.root])
            }
            let mut st = [0u64; 18];
            sys(5, fd as usize, st.as_mut_ptr() as usize, 0);
            self.device = st[0];
            let prev = self.watch.fd;
            if !watch {
                self.watch.fd = -1
            }
            self.walk(fd as usize, 0, self.root, idx);
            self.watch.fd = prev;
            sys(3, fd as usize, 0, 0);
        }
        self.root = old;
        self.onefs = single;
        self.path = saved;
        if !self.cli {
            idx.flush()
        }
    }
}
// Keep the automaton off the recursive directory traversal stack.
#[inline(never)]
fn exclusion(re: &[u8], text: &[u8]) -> bool {
    let mut rx = pattern::Pattern::new();
    rx.compile(re) && rx.matches(text)
}
