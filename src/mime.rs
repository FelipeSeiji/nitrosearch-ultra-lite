// Shared MIME database, indexed by suffix in a bounded open-addressing table.
use super::{p, read, sys};
struct Table {
    buf: [u8; 65535],
    off: [u16; 4096],
    len: usize,
}
static mut TABLE: Table = Table {
    buf: [0; 65535],
    off: [0; 4096],
    len: 0,
};
fn hash(s: &[u8]) -> usize {
    s.iter().fold(0usize, |h, c| {
        h.wrapping_mul(131)
            .wrapping_add(c.to_ascii_lowercase() as usize)
    }) & 4095
}
pub fn init() {
    let t = unsafe { &mut *core::ptr::addr_of_mut!(TABLE) };
    let f = sys(2, p(b"/usr/share/mime/globs\0"), 0, 0);
    if f < 0 {
        return;
    }
    t.len = read(f as usize, &mut t.buf).max(0) as usize;
    sys(3, f as usize, 0, 0);
    let mut off = 0;
    for line in t.buf[..t.len].split(|&b| b == 10) {
        if let Some(i) = line.windows(3).position(|w| w == b":*.") {
            let h = hash(&line[i + 3..]);
            for k in 0..32 {
                let slot = &mut t.off[(h + k) & 4095];
                if *slot == 0 {
                    *slot = (off + 1) as u16;
                    break;
                }
            }
        }
        off += line.len() + 1
    }
}
pub fn get(name: &[u8], folder: bool) -> &'static [u8] {
    if folder {
        return b"inode/directory";
    }
    let t = unsafe { &*core::ptr::addr_of!(TABLE) };
    for (i, _) in name.iter().enumerate().filter(|(_, b)| **b == 46) {
        let suffix = &name[i + 1..];
        let h = hash(suffix);
        for k in 0..32 {
            let n = t.off[(h + k) & 4095];
            if n == 0 {
                break;
            }
            let line = t.buf[n as usize - 1..t.len]
                .split(|&c| c == 10)
                .next()
                .unwrap();
            let j = line.iter().position(|&b| b == 58).unwrap();
            if line[j + 3..].eq_ignore_ascii_case(suffix) {
                return &line[..j];
            }
        }
    }
    b"application/octet-stream"
}
