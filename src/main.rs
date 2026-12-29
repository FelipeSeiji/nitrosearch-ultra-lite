#![no_std]
#![no_main]
mod actions;
mod calendar;
mod clipboard;
mod expr;
mod jobs;
mod menu;
mod mime;
mod options;
mod order;
mod patch;
mod pattern;
mod query;
mod roots;
mod storage;
use core::{
    arch::{asm, global_asm},
    ffi::CStr,
    ptr::addr_of_mut,
};
global_asm!(
    r#"
.global _start
_start:
 mov rdi,rsp
 call start
 ud2
.global strlen
strlen:
 xor eax,eax
3: cmp byte ptr [rdi+rax],0
 je 4f
 inc rax
 jmp 3b
4: ret
.global memcpy
memcpy:
 mov rax,rdi
 mov rcx,rdx
 rep movsb
 ret
.global memset
memset:
 mov r8,rdi
 mov eax,esi
 mov rcx,rdx
 rep stosb
 mov rax,r8
 ret
.global memmove
memmove:
 cmp rdi,rsi
 jbe memcpy
 mov rax,rdi
 lea rdi,[rdi+rdx-1]
 lea rsi,[rsi+rdx-1]
 mov rcx,rdx
 std
 rep movsb
 cld
 ret
.global memcmp
.global bcmp
memcmp:
bcmp:
 xor eax,eax
 mov rcx,rdx
 test rcx,rcx
 je 2f
 repe cmpsb
 je 2f
 movzx eax,byte ptr [rdi-1]
 movzx ecx,byte ptr [rsi-1]
 sub eax,ecx
2: ret
"#
);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    die(b"Falha interna\n")
}
fn quit(n: usize) -> ! {
    unsafe { asm!("syscall",in("rax")60usize,in("rdi")n,options(noreturn)) }
}
fn die(s: &[u8]) -> ! {
    sys(1, 2, p(s), s.len());
    quit(1)
}
fn p(s: &[u8]) -> usize {
    s.as_ptr() as usize
}
fn call(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    let ret: isize;
    unsafe {
        asm!("syscall",inlateout("rax") n=>ret,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,lateout("rcx")_,lateout("r11")_,options(nostack))
    }
    ret
}
fn sys(n: usize, a: usize, b: usize, c: usize) -> isize {
    call(n, a, b, c, 0, 0)
}
fn read(fd: usize, b: &mut [u8]) -> isize {
    sys(0, fd, b.as_mut_ptr() as usize, b.len())
}
fn exact(fd: usize, mut b: &mut [u8]) {
    while !b.is_empty() {
        let n = read(fd, b);
        if n <= 0 {
            die(b"Conexao X11 encerrada\n")
        }
        b = &mut b[n as usize..]
    }
}
fn send(fd: usize, mut b: &[u8]) {
    while !b.is_empty() {
        let n = sys(1, fd, p(b), b.len());
        if n <= 0 {
            quit(1)
        }
        b = &b[n as usize..]
    }
}
fn word(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes([b[i], b[i + 1]]) as usize
}
fn long(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn pair(a: usize, b: usize) -> u32 {
    a as u16 as u32 | ((b as u32) << 16)
}
fn put(b: &mut [u8], a: &[u8]) {
    b[..a.len()].copy_from_slice(a);
    b[a.len()] = 0
}
fn z(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&v| v == 0).unwrap_or(b.len())]
}
fn env(mut e: *const *const i8, name: &[u8]) -> &'static [u8] {
    unsafe {
        while !(*e).is_null() {
            let s = CStr::from_ptr(*e).to_bytes_with_nul();
            if s.starts_with(name) {
                return &s[name.len()..];
            }
            e = e.add(1)
        }
    }
    b"\0"
}
fn field<'a>(s: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = u16::from_be_bytes(s.get(..2)?.try_into().ok()?) as usize;
    let a = s.get(2..2 + n)?;
    *s = &s[n + 2..];
    Some(a)
}
fn auth(mut b: &[u8], num: &[u8]) -> Option<[u8; 16]> {
    while b.len() > 2 {
        let family = u16::from_be_bytes([b[0], b[1]]);
        b = &b[2..];
        let _ = field(&mut b)?;
        let display = field(&mut b)?;
        let name = field(&mut b)?;
        let data = field(&mut b)?;
        if matches!(family, 256 | 65535) && display == num && name == b"MIT-MAGIC-COOKIE-1" {
            return data.try_into().ok();
        }
    }
    None
}
struct X {
    light: bool,
    root: u32,
    wm: u32,
    fd: usize,
    w: u32,
    g: u32,
    buf: [u8; 1024],
    used: usize,
    keys: [[u32; 2]; 256],
}
impl X {
    fn request(&mut self, op: u32, args: &[u32], data: &[u8]) {
        let mut buf = [0u8; 512];
        let n = 1 + args.len() + data.len().div_ceil(4);
        buf[..4].copy_from_slice(&(op | ((n as u32) << 16)).to_le_bytes());
        for (i, a) in args.iter().enumerate() {
            buf[4 + i * 4..8 + i * 4].copy_from_slice(&a.to_le_bytes())
        }
        let off = 4 + args.len() * 4;
        buf[off..off + data.len()].copy_from_slice(data);
        if self.used + n * 4 > self.buf.len() {
            self.flush()
        }
        self.buf[self.used..self.used + n * 4].copy_from_slice(&buf[..n * 4]);
        self.used += n * 4;
    }
    fn flush(&mut self) {
        send(self.fd, &self.buf[..self.used]);
        self.used = 0;
    }
    fn connect(
        e: *const *const i8,
        scratch: &mut [u8],
        clip: &mut clipboard::Clip,
        dims: (usize, usize),
    ) -> Self {
        let display = z(env(e, b"DISPLAY="));
        let Some(tail) = display.strip_prefix(b":") else {
            die(b"Use DISPLAY=:N local\n")
        };
        let num = tail.split(|&a| a == 46).next().unwrap();
        if num.is_empty() || num.len() > 6 || !num.iter().all(u8::is_ascii_digit) {
            quit(1)
        }
        let mut addr = [0u8; 110];
        addr[0] = 1;
        put(&mut addr[2..], b"/tmp/.X11-unix/X");
        put(&mut addr[18..], num);
        let fd = sys(41, 1, 1 | 0x80000, 0) as usize;
        if sys(42, fd, p(&addr), 110) != 0 {
            die(b"Sem servidor X11 local\n")
        }
        let mut path = [0u8; 4096];
        let mut file = env(e, b"XAUTHORITY=");
        if file[0] == 0 {
            let home = z(env(e, b"HOME="));
            put(&mut path, home);
            put(&mut path[home.len()..], b"/.Xauthority");
            file = &path
        }
        let f = sys(2, p(file), 0, 0);
        let mut hello = [0u8; 48];
        hello[0] = 108;
        hello[2] = 11;
        let mut len = 12;
        if f >= 0 {
            let n = read(f as usize, scratch);
            sys(3, f as usize, 0, 0);
            if n > 0 {
                if let Some(cookie) = auth(&scratch[..n as usize], num) {
                    hello[6] = 18;
                    hello[8] = 16;
                    hello[12..30].copy_from_slice(b"MIT-MAGIC-COOKIE-1");
                    hello[32..].copy_from_slice(&cookie);
                    len = 48
                }
            }
        }
        send(fd, &hello[..len]);
        exact(fd, &mut scratch[..8]);
        if scratch[0] != 1 {
            die(b"X11 recusou a conexao\n")
        }
        let size = word(scratch, 6) * 4;
        exact(fd, &mut scratch[..32]);
        let w = long(scratch, 4);
        let root_at = word(scratch, 16).div_ceil(4) * 4 + scratch[21] as usize * 8;
        let first = scratch[26];
        let count = scratch[27] as usize + 1 - first as usize;
        exact(fd, &mut scratch[..root_at + 4]);
        let root = long(scratch, root_at);
        let mut rest = size - 36 - root_at;
        while rest > 0 {
            let n = rest.min(scratch.len());
            exact(fd, &mut scratch[..n]);
            rest -= n
        }
        let mut x = X {
            light: false,
            root,
            wm: 0,
            fd,
            w,
            g: w + 1,
            buf: [0; 1024],
            used: 0,
            keys: [[0; 2]; 256],
        };
        x.request(101, &[pair(first as usize + count * 256, 0)], &[]);
        x.flush();
        exact(fd, &mut scratch[..32]);
        let stride = scratch[1] as usize * 4;
        if scratch[0] != 1 || stride < 4 {
            quit(1)
        }
        for i in 0..count {
            exact(fd, &mut scratch[..stride]);
            x.keys[first as usize + i] = [
                long(scratch, 0),
                if stride >= 8 { long(scratch, 4) } else { 0 },
            ]
        }
        clip.init(&mut x);
        x.request(16, &[15], b"WM_CHANGE_STATE");
        x.flush();
        exact(fd, &mut scratch[..32]);
        x.wm = long(scratch, 8);
        x.request(
            1,
            &[
                w,
                root,
                0,
                pair(dims.0, dims.1),
                pair(0, 1),
                0,
                2 | 2048,
                BG,
                1 | 4 | 8 | 64 | 256 | 32768 | 131072,
            ],
            &[],
        );
        let name = b"NitroSearch Ultra Lite";
        x.request(18, &[w, 39, 31, 8, name.len() as u32], name);
        x.request(45, &[w + 2, 4], b"9x15");
        x.request(55, &[w + 1, w, 1 << 14, w + 2], &[]);
        x.request(8, &[w], &[]);
        x
    }
    fn minimize(&mut self) {
        self.request(
            25,
            &[
                self.root,
                0x180000,
                33 | (32 << 8),
                self.w,
                self.wm,
                3,
                0,
                0,
                0,
                0,
            ],
            &[],
        )
    }
    fn color(&mut self, c: u32) {
        let c = if self.light {
            match c {
                BG => 0xf7fafc,
                BAR => 0xe1e8ef,
                FG => 0x132638,
                DIM => 0x425466,
                GREEN => 0x00695c,
                0x28444b | 0x2b4851 => 0xbce8dd,
                0x1a2934 => 0xe1e8ef,
                _ => c,
            }
        } else {
            c
        };
        self.request(56, &[self.g, 4, c], &[])
    }
    fn rect(&mut self, a: usize, b: usize, w: usize, h: usize, c: u32) {
        self.color(c);
        self.request(70, &[self.w, self.g, pair(a, b), pair(w, h)], &[])
    }
    fn label(&mut self, a: usize, b: usize, s: &[u8], c: u32, max: usize) {
        let n = s.len().min(max).min(250);
        if n == 0 {
            return;
        }
        let mut text = [0u8; 252];
        text[0] = n as u8;
        for i in 0..n {
            text[i + 2] = if s[i].is_ascii_control() { b'?' } else { s[i] }
        }
        self.color(c);
        self.request(74, &[self.w, self.g, pair(a, b)], &text[..n + 2])
    }
}
const BG: u32 = 0x101920;
const BAR: u32 = 0x17252f;
const GREEN: u32 = 0x63e2bc;
const FG: u32 = 0xe8f0f4;
fn run(e: *const *const i8, args: &[&[u8]], wait: bool) -> bool {
    let mut argv = [0usize; 9];
    for (i, arg) in args.iter().enumerate() {
        argv[i] = p(arg)
    }
    let pid = sys(57, 0, 0, 0);
    if pid == 0 {
        sys(59, argv[0], argv.as_ptr() as usize, e as usize);
        quit(127)
    }
    if pid < 0 {
        return false;
    }
    if !wait {
        return true;
    }
    let mut status = 0i32;
    sys(61, pid as usize, addr_of_mut!(status) as usize, 0) == pid && status == 0
}
fn number(mut n: usize, b: &mut [u8; 16]) -> &[u8] {
    let mut i = 16;
    loop {
        i -= 1;
        b[i] = 48 + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return &b[i..];
        }
    }
}
// Flat depth-first stream: length, type, size, modification time, basename. A zero length ends a directory.
struct Index {
    fd: usize,
    buf: [u8; 4096],
    at: usize,
    end: usize,
}
impl Index {
    fn flush(&mut self) {
        send(self.fd, &self.buf[..self.at]);
        self.at = 0
    }
    fn add(&mut self, b: &[u8]) {
        if self.at + b.len() > self.buf.len() {
            self.flush()
        }
        self.buf[self.at..self.at + b.len()].copy_from_slice(b);
        self.at += b.len()
    }
    fn byte(&mut self) -> Option<u8> {
        if self.at == self.end {
            let r = read(self.fd, &mut self.buf);
            if r < 0 {
                die(b"Erro ao ler indice\n")
            }
            if r == 0 {
                return None;
            }
            self.at = 0;
            self.end = r as usize
        }
        self.at += 1;
        Some(self.buf[self.at - 1])
    }
}
fn kind(s: &[u8]) -> u8 {
    let Some(i) = s.iter().rposition(|&b| b == 46) else {
        return 6;
    };
    let sets: &[&[u8]] = &[
        b"pdf doc docx odt xls xlsx ods ppt pptx odp txt md csv rtf epub",
        b"jpg jpeg png gif bmp svg webp avif heic tif tiff",
        b"mp3 flac wav ogg m4a aac opus",
        b"mp4 mkv avi webm mov m4v",
    ];
    for (n, set) in sets.iter().enumerate() {
        if set
            .split(|&b| b == 32)
            .any(|e| e.eq_ignore_ascii_case(&s[i + 1..]))
        {
            return n as u8 + 2;
        }
    }
    6
}
fn convert(s: &[u8], out: &mut [u8], fold: bool) -> usize {
    let mut n = 0;
    for c in core::str::from_utf8(s).unwrap_or("").chars() {
        if n == out.len() {
            break;
        }
        if fold && ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        out[n] = if fold {
            match c {
                'á' | 'ã' | 'â' | 'à' | 'ä' | 'Á' | 'Ã' | 'Â' | 'À' | 'Ä' => 97,
                'é' | 'ê' | 'è' | 'ë' | 'É' | 'Ê' | 'È' | 'Ë' => 101,
                'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 105,
                'ó' | 'ô' | 'õ' | 'ò' | 'ö' | 'Ó' | 'Ô' | 'Õ' | 'Ò' | 'Ö' => 111,
                'ú' | 'ü' | 'ù' | 'û' | 'Ú' | 'Ü' | 'Ù' | 'Û' => 117,
                'ç' | 'Ç' => 99,
                'ñ' | 'Ñ' => 110,
                _ if c.is_ascii() => c.to_ascii_lowercase() as u8,
                _ => {
                    let c = c.to_lowercase().next().unwrap_or(c);
                    if n + c.len_utf8() > out.len() {
                        break;
                    }
                    n += c.encode_utf8(&mut out[n..]).len();
                    continue;
                }
            }
        } else {
            u8::try_from(c).unwrap_or(b'?')
        };
        n += 1
    }
    if n == 0 && !s.is_empty() {
        n = s.len().min(out.len());
        out[..n].copy_from_slice(&s[..n])
    }
    n
}
const PAGE: usize = 32;
struct Search {
    path: [u8; 4096],
    root: usize,
    rows: [u8; 4096 * PAGE],
    offsets: [usize; PAGE + 1],
    types: [u8; PAGE],
    query: [u8; 1024],
    filter: u8,
    total: usize,
    hits: usize,
    top: usize,
    errors: usize,
    hidden: bool,
    cli: bool,
    sort: i8,
    sizes: [u64; PAGE],
    times: [i64; PAGE],
    case: bool,
    path_mode: bool,
    regex: bool,
    use_re: bool,
    invalid: bool,
    pattern: expr::Program,
    watch: storage::Watch,
    selection: clipboard::Selection,
    clip: clipboard::Clip,
    exclude: [u8; 1024],
    extra: [u8; 2048],
    part: u8,
    shallow: bool,
    onefs: bool,
    device: u64,
}
static mut SEARCH: Search = Search {
    path: [0; 4096],
    root: 0,
    rows: [0; 4096 * PAGE],
    offsets: [0; PAGE + 1],
    types: [0; PAGE],
    query: [0; 1024],
    filter: 0,
    total: 0,
    hits: 0,
    top: 0,
    errors: 0,
    hidden: false,
    cli: false,
    sort: 0,
    sizes: [0; PAGE],
    times: [0; PAGE],
    case: false,
    path_mode: false,
    regex: false,
    use_re: false,
    invalid: false,
    pattern: expr::Program::new(),
    watch: storage::Watch {
        ids: [0; 512],
        offsets: [0; 512],
        dirty: 0,
        full: false,
        fan: false,
        fd: 0,
        count: 0,
        partial: false,
        due: 0,
    },
    selection: clipboard::Selection::new(),
    clip: clipboard::Clip::new(),
    exclude: [0; 1024],
    extra: [0; 2048],
    part: 0,
    shallow: false,
    onefs: false,
    device: 0,
};
impl Search {
    fn prepare(&mut self, input: &[u8], cfg: &options::Settings) {
        self.query.fill(0);
        let mut raw = z(input);
        let mut expanded = [0; 1024];
        for id in 4..12 {
            let m = cfg.slot(id);
            if let Some(i) = m.iter().position(|&c| c == 61) {
                if raw.starts_with(&m[..i]) && raw.get(i) == Some(&58) {
                    let v = &m[i + 1..];
                    let tail = &raw[i + 1..];
                    if v.len() + tail.len() + 3 >= 1024 {
                        self.invalid = true;
                        return;
                    }
                    expanded[0] = 40;
                    put(&mut expanded[1..], v);
                    put(&mut expanded[1 + v.len()..], b") ");
                    put(&mut expanded[3 + v.len()..], tail);
                    raw = z(&expanded);
                    break;
                }
            }
        }
        put(&mut self.query, raw);
        self.use_re = self.regex || raw.starts_with(b"regex:");
        self.invalid = !self.pattern.compile(
            raw,
            self.case
                || cfg.on(options::AUTOCASE)
                    && raw.split(|&c| c == 32).any(|v| {
                        !matches!(v, b"AND" | b"OR" | b"NOT")
                            && v.iter().any(u8::is_ascii_uppercase)
                    }),
            self.path_mode || cfg.on(options::AUTOPATH) && raw.contains(&47),
            self.regex,
        )
    }
    fn accept(&mut self, base: usize, name: &[u8], k: u8, bytes: u64, modified: i64) {
        if self.invalid
            || (self.filter != 0 && self.filter != k)
            || !self
                .pattern
                .matches(&self.path[..base], name, k == 1, bytes, modified)
        {
            return;
        }
        let pos = self.hits;
        self.hits += 1;
        if self.sort != 0 {
            unsafe {
                (&mut *addr_of_mut!(order::SORT)).add(&self.path[..base], name, k, bytes, modified)
            }
        } else if self.clip.collecting {
            if self.selection.has(pos) {
                self.clip.add(&self.path[..base], name)
            }
        } else if self.cli {
            send(1, &self.path[..base]);
            send(1, name);
            send(1, b"\n")
        } else if (self.top..self.top + PAGE).contains(&pos) {
            let i = pos - self.top;
            let off = self.offsets[i];
            self.offsets[i + 1] = off + base + name.len() + 1;
            let row = &mut self.rows[off..];
            row[..base].copy_from_slice(&self.path[..base]);
            put(&mut row[base..], name);
            self.types[i] = k;
            self.sizes[i] = bytes;
            self.times[i] = modified
        }
    }
    fn display(&mut self, pos: usize, d: &[u8], name: &[u8], k: u8, bytes: u64, modified: i64) {
        if self.clip.collecting {
            if self.selection.has(pos) {
                self.clip.add(d, name)
            }
            return;
        }
        if self.cli {
            send(1, d);
            send(1, name);
            send(1, b"\n");
            return;
        }
        let i = pos - self.top;
        let off = self.offsets[i];
        self.offsets[i + 1] = off + d.len() + name.len() + 1;
        let row = &mut self.rows[off..];
        row[..d.len()].copy_from_slice(d);
        put(&mut row[d.len()..], name);
        self.types[i] = k;
        self.sizes[i] = bytes;
        self.times[i] = modified
    }
    fn results(&mut self, idx: &mut Index, top: usize, fresh: bool) {
        if self.sort == 0 {
            self.find(idx, top);
            return;
        }
        let ptr = addr_of_mut!(order::SORT);
        if fresh {
            unsafe { (*ptr).start(self.sort) }
            self.find(idx, 0);
            unsafe { (*ptr).finish() }
        }
        unsafe { (*ptr).page(self, top) }
    }
    fn walk(&mut self, fd: usize, depth: usize, base: usize, idx: &mut Index) {
        self.path[base] = 0;
        if !self.shallow {
            self.watch.add(&self.path[..=base], idx);
        }
        let mut buf = [0u8; 512];
        loop {
            let len = sys(217, fd, buf.as_mut_ptr() as usize, buf.len());
            if len <= 0 {
                if len < 0 {
                    self.errors += 1
                }
                break;
            }
            let mut off = 0;
            while off < len as usize {
                let entry = &buf[off..len as usize];
                off += word(entry, 16);
                let name = z(&entry[19..]);
                if storage::ignore(name)
                    || name == b"."
                    || name == b".."
                    || (!self.hidden && name[0] == 46)
                {
                    continue;
                }
                if name.len() > 255 || base + name.len() + 1 >= 4096 {
                    self.errors += 1;
                    continue;
                }
                if self.exclude[0] != 0 && self.exclude_match(name, base) {
                    continue;
                }
                // Linux x86_64 struct stat: mode, size, mtime. Do not follow symlinks.
                let mut stat = [0u64; 18];
                if call(262, fd, p(&entry[19..]), stat.as_mut_ptr() as usize, 256, 0) != 0 {
                    self.errors += 1;
                    continue;
                }
                let folder = stat[3] & 0xf000 == 0x4000;
                if self.shallow && folder || self.onefs && stat[0] != self.device {
                    continue;
                }
                let bytes = stat[6];
                let modified = stat[11] as i64;
                let k = if folder { 1 } else { kind(name) };
                self.total += 1;
                if self.cli {
                    self.accept(base, name, k, bytes, modified)
                } else {
                    idx.add(&[name.len() as u8, k]);
                    idx.add(&bytes.to_le_bytes());
                    idx.add(&modified.to_le_bytes());
                    idx.add(name)
                }
                if folder {
                    let child = if depth < 128 {
                        call(257, fd, p(&entry[19..]), 0x30000, 0, 0)
                    } else {
                        -1
                    };
                    if child >= 0 {
                        put(&mut self.path[base..], name);
                        self.path[base + name.len()] = 47;
                        self.walk(child as usize, depth + 1, base + name.len() + 1, idx);
                        sys(3, child as usize, 0, 0);
                    } else {
                        self.errors += 1
                    }
                    if !self.cli {
                        idx.add(&[0])
                    }
                }
            }
        }
    }
    fn build(&mut self, idx: &mut Index) {
        self.total = 0;
        self.errors = 0;
        self.hits = 0;
        if !self.cli {
            if sys(77, idx.fd, 0, 0) != 0 {
                die(b"Erro no indice\n")
            }
            sys(8, idx.fd, 0, 0);
            idx.at = 0;
        }
        if self.extra[0] != 0 {
            self.root_list(idx);
            return;
        }
        let fd = sys(2, p(b".\0"), 65536, 0);
        if fd < 0 {
            die(b"Pasta inacessivel\n")
        }
        let mut st = [0u64; 18];
        sys(5, fd as usize, st.as_mut_ptr() as usize, 0);
        self.device = st[0];
        self.walk(fd as usize, 0, self.root, idx);
        sys(3, fd as usize, 0, 0);
        if !self.cli {
            idx.flush()
        }
    }
    fn find(&mut self, idx: &mut Index, top: usize) {
        idx.at = 0;
        idx.end = 0;
        sys(8, idx.fd, 0, 0);
        self.hits = 0;
        self.top = top;
        let original = self.path;
        let mut floor = self.root;
        let mut base = self.root;
        let mut name = [0; 256];
        let mut ordinal = 0;
        while let Some(len) = idx.byte() {
            if len == 0 && base == floor {
                floor = u16::from_le_bytes([idx.byte().unwrap(), idx.byte().unwrap()]) as usize;
                base = floor;
                for b in &mut self.path[..base] {
                    *b = idx.byte().unwrap()
                }
                continue;
            }
            if len == 0 {
                base = self.path[..base - 1]
                    .iter()
                    .rposition(|&v| v == 47)
                    .unwrap()
                    + 1;
                continue;
            }
            let k = idx.byte().unwrap();
            let mut get = || u64::from_le_bytes(core::array::from_fn(|_| idx.byte().unwrap()));
            let bytes = get();
            let modified = get() as i64;
            let s = &mut name[..len as usize];
            for b in s.iter_mut() {
                *b = idx.byte().unwrap()
            }
            if self.part == 1 && ordinal >= self.total / 2 {
                break;
            }
            if self.part != 2 || ordinal >= self.total / 2 {
                self.accept(base, s, k, bytes, modified)
            }
            ordinal += 1;
            if k == 1 {
                put(&mut self.path[base..], s);
                base += s.len();
                self.path[base] = 47;
                base += 1
            }
        }
        self.path = original;
    }
}
const TABS: [&[u8]; 7] = [
    b"Tudo",
    b"Pastas",
    b"Documentos",
    b"Imagens",
    b"Audio",
    b"Video",
    b"Outros",
];
const DIM: u32 = 0xa7bdd2;
fn label(x: &mut X, a: usize, b: usize, s: &[u8], c: u32, max: usize) {
    let mut t = [0; 252];
    let n = convert(s, &mut t, false);
    x.label(a, b, &t[..n], c, max)
}

fn date(ts: i64) -> [u8; 10] {
    let days = ts.div_euclid(86400) + 719468;
    let era = days.div_euclid(146097);
    let d = days.rem_euclid(146097);
    let yy = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let dy = d - (365 * yy + yy / 4 - yy / 100);
    let mp = (5 * dy + 2) / 153;
    let dd = dy - (153 * mp + 2) / 5 + 1;
    let mm = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = era * 400 + yy + if mm <= 2 { 1 } else { 0 };
    if !(0..=9999).contains(&y) {
        return *b"----------";
    }
    let mut out = *b"0000-00-00";
    for (mut val, mut pos, n) in [(y, 3, 4), (mm, 6, 2), (dd, 9, 2)] {
        for _ in 0..n {
            out[pos] += (val % 10) as u8;
            val /= 10;
            pos = pos.saturating_sub(1)
        }
    }
    out
}
fn length(binary: bool, n: u64, buf: &mut [u8; 16]) -> &[u8] {
    let mut u = 0;
    let mut v = n;
    let factor = if binary { 1024 } else { 1000 };
    while v >= factor && u < 6 {
        u += 1;
        v /= factor
    }
    let unit = if !binary {
        [b"B".as_slice(), b"kB", b"MB", b"GB", b"TB", b"PB", b"EB"][u]
    } else {
        [
            b"B".as_slice(),
            b"KiB",
            b"MiB",
            b"GiB",
            b"TiB",
            b"PiB",
            b"EiB",
        ][u]
    };
    let mut tmp = [0; 16];
    let d = number(v as usize, &mut tmp);
    buf[..d.len()].copy_from_slice(d);
    buf[d.len()] = 32;
    buf[d.len() + 1..d.len() + 1 + unit.len()].copy_from_slice(unit);
    &buf[..d.len() + 1 + unit.len()]
}
#[no_mangle]
unsafe extern "C" fn start(stack: *const usize) -> ! {
    let argc = *stack;
    let e = stack.add(argc + 2) as *const *const i8;
    let s = &mut *addr_of_mut!(SEARCH);
    s.watch = storage::Watch::new();
    let mut dir = env(e, b"HOME=");
    let mut input = [0; 1024];
    let mut q = false;
    let mut persist = true;
    let mut monitor = true;
    let mut interval = 60usize;
    let mut fan = false;
    let mut status = true;
    let mut filters = true;
    let mut button = false;
    let mut extension = false;
    let prefs = argc == 1;
    let mut cfg = options::Settings::new(if prefs { dir } else { b"" });
    if prefs {
        cfg.apply(s);
        interval = cfg.clock();
        fan = cfg.on(options::FAN);
        status = cfg.on(20);
        filters = cfg.on(21);
        persist = cfg.on(22);
        monitor = cfg.on(23);
        button = cfg.on(24);
        s.hidden = cfg.on(25);
        s.case = cfg.on(26);
        s.path_mode = cfg.on(27);
        s.regex = cfg.on(28);
        extension = cfg.on(68);
        if cfg.on(options::RESTORE) {
            s.sort = cfg.data[30] as i8
        }
    }
    let cache = storage::path(env(e, b"HOME="));
    for j in 0..argc - 1 {
        let a = CStr::from_ptr(*stack.add(2 + j) as *const i8).to_bytes_with_nul();
        if q {
            if a.len() > 1024 {
                quit(2)
            }
            put(&mut input, z(a));
            q = false;
            continue;
        }
        match z(a) {
            b"--one-file-system" => s.onefs = true,
            b"--fanotify" => fan = true,
            t if t.starts_with(b"--interval=") => {
                interval = query::number(&t[11..]).unwrap_or(60).clamp(2, 86400) as usize
            }
            t if t.starts_with(b"--roots=") && t.len() < 2056 => put(&mut s.extra, &t[8..]),
            b"--private" => persist = false,
            b"--no-watch" => monitor = false,
            b"--regex" => s.regex = true,
            b"--case" => s.case = true,
            b"--path" => s.path_mode = true,
            t if t.starts_with(b"--exclude=") && t.len() < 1034 => put(&mut s.exclude, &t[10..]),
            t if t.starts_with(b"--sort=") => {
                let v = &t[7..];
                s.sort = match v.strip_prefix(b"-").unwrap_or(v) {
                    b"name" => 1,
                    b"path" => 2,
                    b"size" => 3,
                    b"date" => 4,
                    b"ext" => 5,
                    b"type" => 6,
                    _ => quit(2),
                };
                if v.starts_with(b"-") {
                    s.sort = -s.sort
                }
            }
            b"--cli" => s.cli = true,
            b"--hidden" => s.hidden = true,
            b"-q" => q = true,
            b"--help" => {
                send(
                    1,
                    b"nitrosearch-ultra-lite [--cli] [--hidden] [--private] [--no-watch] [--case] [--path] [--regex] [--roots='/a;/b|local'] [--one-file-system] [--interval=N] [--fanotify] [--exclude='a;b'] [--sort=[-]name|path|size|date|ext|type] [-q 'termos ext:pdf'] [pasta]\n",
                );
                quit(0)
            }
            _ if a[0] == 45 => quit(2),
            _ => dir = a,
        }
    }
    if q || sys(80, p(dir), 0, 0) != 0 {
        die(b"Verifique os argumentos e a pasta\n")
    }
    if sys(79, s.path.as_mut_ptr() as usize, 4096, 0) < 0 {
        quit(1)
    }
    s.root = z(&s.path).len();
    if s.root > 1 {
        s.path[s.root] = 47;
        s.root += 1
    }
    mime::init();
    s.prepare(&input, &cfg);
    if !prefs && (s.exclude[0] != 0 || s.extra[0] != 0 || s.onefs) {
        persist = false
    }
    let mut idx = Index {
        fd: 0,
        buf: [0; 4096],
        at: 0,
        end: 0,
    };
    if s.cli {
        if s.invalid {
            die(b"Consulta invalida ou muito longa\n")
        }
        let ptr = addr_of_mut!(order::SORT);
        if s.sort != 0 {
            (*ptr).start(s.sort)
        }
        s.build(&mut idx);
        if s.sort != 0 {
            (*ptr).finish();
            (*ptr).page(s, 0)
        }
        if s.errors > 0 {
            die(b"Leitura parcial\n")
        }
        quit(0)
    }
    let file = sys(2, p(b"/var/tmp\0"), 0x490002, 0o600);
    if file < 0 {
        die(b"Precisa de O_TMPFILE em /var/tmp\n")
    }
    idx.fd = file as usize;
    let mut x = X::connect(e, &mut idx.buf, &mut s.clip, cfg.dims());
    let (mut width, mut height, mut sel, mut top) = (cfg.dims().0, cfg.dims().1, 0usize, 0usize);
    let cached = persist
        && s.exclude[0] == 0
        && s.extra[0] == 0
        && !s.onefs
        && storage::load(&cache, s, &mut idx);
    let mut reload = !cached;
    let mut warm = cached && (monitor || prefs && cfg.on(options::SCAN));
    let mut auto = false;
    let mut saved = cached;
    let mut menu = menu::Menu { open: None, row: 0 };
    let mut panel = 0usize;
    let mut feedback: &[u8] = b"";
    let mut search = true;
    let mut scan = jobs::Job::new();
    let mut find = jobs::Job::new();
    let mut second = jobs::Job::new();
    let mut pending = false;
    let mut reload_delta = false;
    let mut focus_list = false;
    let mut resize: Option<(usize, usize, usize)> = None;
    let mut drag: Option<usize> = None;
    let mut popup = actions::Popup::new();
    let mut hover: Option<usize> = None;
    let mut manual = false;
    let mut submitted = [0; 1024];
    let mut help = false;
    let mut last = (0u32, usize::MAX);
    let mut events = [0; 2048];
    let mut digits = [0; 16];
    loop {
        x.light = cfg.on(options::LIGHT);
        if prefs {
            for (i, v) in [
                (20, status as u8),
                (21, filters as u8),
                (22, persist as u8),
                (23, monitor as u8),
                (24, button as u8),
                (25, s.hidden as u8),
                (26, s.case as u8),
                (27, s.path_mode as u8),
                (28, s.regex as u8),
                (30, s.sort as u8),
                (68, extension as u8),
            ] {
                if cfg.data[i] != v {
                    cfg.data[i] = v;
                    cfg.dirty = true
                }
            }
            if cfg.on(options::RESTORE)
                && cfg.dims() != (width, height)
                && width >= 670
                && height >= 450
            {
                cfg.set16(32, width);
                cfg.set16(34, height)
            }
            cfg.save()
        }
        let rows = (height.saturating_sub(173) / 27).clamp(1, PAGE);
        if reload {
            s.watch.fan = fan && s.extra[0] == 0;
            scan.scan(s, &mut idx, monitor, reload_delta);
            reload_delta = false;
            reload = false
        }
        if search {
            find.cancel();
            second.cancel();
            pending = false;
            if !cfg.on(options::MANUAL) {
                manual = false
            }
            if !manual {
                submitted = input
            }
            s.prepare(&submitted, &cfg);
            if auto {
                s.selection.set(false);
                s.selection.explicit = false
            }
            if !auto {
                s.selection.set(false);
                s.selection.explicit = false;
                sel = 0;
                top = 0;
            }
            auto = false;
            search = false;
            last.1 = usize::MAX;
            if cfg.on(options::HIDE) && submitted[0] == 0 {
                s.hits = 0
            } else if s.total > 6000 {
                let parallel = s.sort == 0 && s.total > 30000 && s.query[0] != 0;
                find.search(s, &mut idx, if parallel { 1 } else { 0 });
                if parallel {
                    second.search(s, &mut idx, 2)
                }
                s.hits = 0;
                s.top = 0;
            } else {
                s.results(&mut idx, 0, true)
            }
        }
        sel = sel.min(s.hits.saturating_sub(1));
        top = top.min(sel).max((sel + 1).saturating_sub(rows));
        if s.hits > 0 && (top < s.top || top + rows > s.top + PAGE) {
            let offset = if top < s.top {
                top.saturating_sub(PAGE - rows)
            } else {
                top
            };
            s.results(&mut idx, offset, false)
        }
        x.rect(0, 0, width, height, BG);
        let right = width.max(160);
        let extra = if button { 116 } else { 0 };
        x.rect(16, 46, width.saturating_sub(32), 34, BAR);
        x.rect(16, 79, width.saturating_sub(32), 2, GREEN);
        x.label(28, 68, b">", GREEN, 1);
        if input[0] == 0 {
            x.label(
                50,
                68,
                b"Digite um nome ou combine termos com ext:pdf",
                DIM,
                50,
            )
        } else {
            let mut text = [0; 1024];
            let n = convert(z(&input), &mut text, false);
            let cap = (width.saturating_sub(80 + extra) / 9).min(240);
            x.label(50, 68, &text[n.saturating_sub(cap)..n], FG, cap)
        }
        if button {
            x.rect(right - 126, 46, 110, 33, GREEN);
            x.label(right - 111, 68, b"Pesquisar", BG, 10)
        }
        if filters {
            for (i, t) in TABS.iter().enumerate() {
                let active = s.filter as usize == i;
                x.rect(16 + i * 108, 90, 102, 25, if active { GREEN } else { BAR });
                x.label(22 + i * 108, 108, t, if active { BG } else { FG }, 11)
            }
        } else {
            label(
                &mut x,
                24,
                108,
                &s.path[..s.root],
                DIM,
                width.saturating_sub(50) / 9,
            )
        }
        let mut cols = [(0usize, 0usize, 0i8); 6];
        let mut pos = 22;
        let mut col = 0;
        let total: usize = (0..6)
            .filter(|i| cfg.on(64 + i))
            .map(|i| cfg.data[48 + i].max(1) as usize)
            .sum();
        for &id in &cfg.data[40..46] {
            let j = id as usize - 1;
            if !cfg.on(64 + j) {
                continue;
            }
            let w = width.saturating_sub(47) * cfg.data[48 + j].max(1) as usize / total;
            cols[col] = (pos, w, id as i8);
            col += 1;
            x.rect(pos + w.saturating_sub(3), 122, 1, 15, DIM);
            let active = s.sort.abs() == id as i8;
            label(
                &mut x,
                pos,
                135,
                options::LABELS[j].as_bytes(),
                if active { GREEN } else { DIM },
                w.saturating_sub(16) / 9,
            );
            if active {
                x.label(
                    pos + w.saturating_sub(15),
                    135,
                    if s.sort > 0 { b"^" } else { b"v" },
                    GREEN,
                    1,
                )
            }
            pos += w
        }
        for row in 0..rows.min(s.hits.saturating_sub(top)) {
            let i = top + row - s.top;
            let path = z(&s.rows[s.offsets[i]..s.offsets[i + 1]]);
            let cut = path.iter().rposition(|&b| b == 47).unwrap();
            let y = 143 + 27 * row;
            if if s.selection.explicit {
                s.selection.has(top + row)
            } else {
                top + row == sel
            } {
                x.rect(16, y, width.saturating_sub(32), 27, 0x28444b);
                x.rect(16, y, 3, 27, GREEN)
            }
            let folder = s.types[i] == 1;
            let n = &path[cut + 1..];
            for &(mut a, mut w, id) in &cols[..col] {
                if id == 1 && cfg.on(options::ICONS) {
                    let c = if folder { 0xffce89 } else { 0x94bcfa };
                    x.rect(a + 5, y + 9, if folder { 14 } else { 9 }, 10, c);
                    if folder {
                        x.rect(a + 5, y + 7, 6, 3, c)
                    }
                    a += 25;
                    w = w.saturating_sub(25)
                }
                let datebuf = date(s.times[i]);
                let v: &[u8] = match id {
                    1 => n,
                    2 => &path[..cut.max(1)],
                    3 if !folder => length(cfg.on(options::BINARY), s.sizes[i], &mut digits),
                    4 => &datebuf,
                    5 if !folder => n
                        .iter()
                        .rposition(|&c| c == 46)
                        .map(|j| &n[j + 1..])
                        .unwrap_or(b""),
                    6 => mime::get(n, folder),
                    _ => b"",
                };
                let cap = w.saturating_sub(10) / 9;
                label(&mut x, a, y + 19, v, if id == 1 { FG } else { DIM }, cap);
                let q = z(&s.query);
                if id <= 2 && cfg.on(options::HILITE) && !q.is_empty() && v.is_ascii() {
                    if let Some(i) = v
                        .windows(q.len())
                        .position(|part| part.eq_ignore_ascii_case(q))
                    {
                        if i < cap {
                            label(
                                &mut x,
                                a + 9 * i,
                                y + 19,
                                &v[i..i + q.len()],
                                GREEN,
                                cap - i,
                            )
                        }
                    }
                }
            }
        }
        if s.hits == 0 {
            x.label(
                28,
                175,
                if find.busy() || second.busy() {
                    b"Pesquisando..."
                } else if scan.busy() {
                    b"Atualizando indice... Esc cancela"
                } else if s.invalid {
                    b"Consulta invalida ou muito longa"
                } else {
                    b"Nenhum resultado"
                },
                DIM,
                50,
            )
        }
        let y = height.max(30) - 30;
        if status {
            x.rect(0, y, width, 30, BAR);
            let count = number(s.hits, &mut digits);
            x.label(16, y + 20, count, GREEN, 12);
            let dx = 24 + count.len() * 9;
            x.label(dx, y + 20, b"de", DIM, 2);
            x.label(dx + 27, y + 20, number(s.total, &mut digits), FG, 12);
            if !feedback.is_empty() {
                x.label(210, y + 20, feedback, GREEN, 43)
            } else if s.selection.explicit {
                x.label(210, y + 20, b"Selecionados", DIM, 14);
                x.label(
                    335,
                    y + 20,
                    number(s.selection.count(s.hits), &mut digits),
                    GREEN,
                    11,
                )
            } else {
                x.label(
                    210,
                    y + 20,
                    if s.use_re { b"Regex" } else { b"Texto" },
                    FG,
                    6,
                );
                x.label(
                    277,
                    y + 20,
                    if s.path_mode { b"Caminho" } else { b"Nome" },
                    DIM,
                    8,
                );
                if s.case {
                    x.label(360, y + 20, b"Aa", GREEN, 2)
                }
                if s.hidden {
                    x.label(400, y + 20, b"Ocultos", GREEN, 8)
                }
                if s.errors > 0 {
                    x.label(486, y + 20, b"Parcial", 0xffbc89, 7)
                }
            }
            if width >= 740 {
                x.label(
                    width - 202,
                    y + 20,
                    if !monitor {
                        b"Manual"
                    } else if s.watch.partial {
                        b"Auto 60s"
                    } else {
                        b"Ao vivo"
                    },
                    GREEN,
                    9,
                );
                x.label(
                    width - 109,
                    y + 20,
                    if saved {
                        b"Salvo"
                    } else if persist {
                        b"Sem cache"
                    } else {
                        b"Privado"
                    },
                    DIM,
                    11,
                )
            }
        }
        let track = rows * 27;
        let limit = s.hits.saturating_sub(rows);
        let thumb = (track * rows / s.hits.max(1)).clamp(20, track);
        let travel = track - thumb;
        let start = 143 + top * travel / limit.max(1);
        if limit > 0 {
            x.rect(right - 15, 143, 12, track, BAR);
            x.rect(right - 14, start, 10, thumb, GREEN)
        }
        if help && panel == 16 {
            cfg.draw(&mut x, width, height, monitor, persist, s.hidden)
        } else if help {
            x.rect(0, 86, width, height.saturating_sub(116), BG);
            x.rect(18, 86, width.saturating_sub(36), 245, BAR);
            let lines: &[&str] = match panel {
                43 => &[
                    "NitroSearch Ultra Lite    0.6.0",
                    "Busca local para Linux x86_64",
                    "Motor proprio em Rust sem std e interface X11.",
                    "F1 abre o guia. Esc volta para os resultados.",
                ],
                _ => &[
                    "Guia de pesquisa                                      Esc para voltar",
                    "relatorio ext:pdf;txt         Nome e extensoes",
                    "size:>=1mb size:<5mb          Tamanho",
                    "dm:>=2025-01-01               Modificacao (UTC)",
                    "path:documentos !rascunho     Local e exclusao",
                    "folder:fotos | file:ata       Alternativas",
                    r"regex:^ata-[0-9]+\.pdf$       Expressao regular",
                    "Clique nas colunas para ordenar. F5 atualiza o indice.",
                ],
            };
            for (i, t) in lines.iter().enumerate() {
                x.label(
                    36,
                    114 + i * 28,
                    t.as_bytes(),
                    if i == 0 { GREEN } else { FG },
                    width.saturating_sub(72) / 9,
                )
            }
        }
        let marks = [
            (4, monitor),
            (5, persist),
            (20, status),
            (21, filters),
            (22, button),
            (23, s.hidden),
            (24, s.sort == 0),
            (25, extension),
            (26, cfg.on(65)),
            (27, cfg.on(69)),
            (28, cfg.on(66)),
            (29, cfg.on(67)),
            (30, s.path_mode),
            (31, s.case),
            (32, s.regex),
        ]
        .map(|(id, active)| if active { id } else { 100 });
        menu.draw(
            &mut x,
            width,
            &marks,
            if scan.busy() {
                b"Indexando... Esc"
            } else if find.busy() || second.busy() {
                b"Pesquisando..."
            } else {
                b"NitroSearch Ultra Lite"
            },
        );
        if !help && menu.open.is_none() && cfg.on(options::HINT) {
            if let Some(i) = hover {
                if (s.top..s.top + PAGE).contains(&i) && i < s.hits {
                    let path = z(&s.rows[s.offsets[i - s.top]..]);
                    x.rect(12, height.saturating_sub(30), width, 30, BAR);
                    label(
                        &mut x,
                        22,
                        height.saturating_sub(10),
                        path,
                        FG,
                        width.saturating_sub(40) / 9,
                    )
                }
            }
        }
        popup.draw(&mut x, width, height);
        x.flush();
        if warm {
            warm = false;
            if monitor || cfg.on(options::SCAN) {
                s.watch.due = storage::now()
                    + if cfg.on(options::SCAN) {
                        1200
                    } else {
                        interval * 1000
                    };
            }
        }
        let signal = if find.busy() {
            find.signal
        } else {
            second.signal
        };
        match s.watch.wait(x.fd, s.hidden, scan.signal, signal) {
            1 => {
                auto = true;
                reload = true;
                reload_delta = s.watch.can_patch();
                continue;
            }
            2 => {
                find.cancel();
                second.cancel();
                pending = false;
                if scan.scanned(s, &mut idx) {
                    saved = persist
                        && s.extra[0] == 0
                        && s.exclude[0] == 0
                        && !s.onefs
                        && storage::save(&cache, s, &mut idx);
                    if monitor && (s.watch.partial || interval != 60) {
                        s.watch.due = storage::now() + interval * 1000
                    }
                    auto = true;
                    search = true;
                } else {
                    feedback = b"Falha ao atualizar indice"
                }
                continue;
            }
            3 => {
                if find.busy() {
                    if !find.results(s, false) {
                        second.cancel();
                        feedback = b"Falha na pesquisa"
                    }
                    pending = second.busy();
                } else {
                    if !second.results(s, pending) {
                        feedback = b"Falha parcial na pesquisa"
                    }
                    pending = false
                }
                continue;
            }
            _ => (),
        }
        let n = read(x.fd, &mut events);
        if n <= 0 {
            quit(0)
        }
        let len = (n as usize).next_multiple_of(32);
        exact(x.fd, &mut events[n as usize..len]);
        for ev in events[..len].chunks_exact(32) {
            let mut ctrl = word(ev, 28) & 4 != 0;
            let typ = ev[0] & 127;
            if typ == 30 {
                s.clip.respond(&mut x, ev);
                continue;
            }
            if typ == 2 || typ == 4 {
                feedback = b""
            }
            let k = x.keys[ev[1] as usize];
            let keycode = if word(ev, 28) & 1 != 0 && k[1] != 0 {
                k[1]
            } else {
                k[0]
            };
            if typ == 5 {
                resize = None
            }
            if let (6, Some((id, origin, weight))) = (typ, resize) {
                let delta = (word(ev, 24) as i16 as isize - origin as isize) * total as isize
                    / width.max(1) as isize;
                cfg.data[48 + id] = (weight as isize + delta).clamp(5, 99) as u8;
                cfg.dirty = true;
                continue;
            }
            if typ == 6 {
                let b = word(ev, 26);
                hover = if (143..143 + 27 * rows).contains(&b) {
                    Some(top + (b - 143) / 27)
                } else {
                    None
                }
            } else if typ == 2 || typ == 4 {
                hover = None
            }
            if popup.mode != 0 && matches!(typ, 2 | 4) && !(ctrl && keycode == 113) {
                match popup.event(&mut x, s, e, ev, keycode) {
                    1 => reload = true,
                    2 => feedback = b"Falha ou item alterado",
                    3 => feedback = b"Copiado",
                    _ => (),
                }
                continue;
            }
            if !help && typ == 2 && menu.open.is_none() {
                if ctrl && keycode == 102 {
                    focus_list = false;
                    input[0] = 0;
                    manual = false;
                    search = true;
                    continue;
                }
                if keycode == 0xffc3 && word(ev, 28) & 1 != 0 {
                    focus_list = !focus_list;
                    feedback = if focus_list {
                        b"Lista: Espaco para previa"
                    } else {
                        b"Pesquisa"
                    };
                    continue;
                }
                if keycode == 0xffc7 {
                    x.minimize();
                    continue;
                }
                if matches!(keycode, 0xff50..=0xff57) {
                    focus_list = true
                }
                if (33..=126).contains(&keycode) && !ctrl {
                    focus_list = false
                }
                let id = match keycode {
                    0xffff => {
                        if word(ev, 28) & 1 != 0 {
                            12
                        } else {
                            11
                        }
                    }
                    0xff0d if word(ev, 28) & 8 != 0 => 9,
                    0xff67 => 13,
                    32 if ctrl || focus_list => 10,
                    _ => 0,
                };
                if id != 0 {
                    popup.show(s, sel, 100, 145, width, height, id);
                    continue;
                }
            }
            if help && panel == 16 && matches!(typ, 2 | 4) && !(ctrl && keycode == 113) {
                let res = cfg.event(ev, keycode, width, height);
                extension = cfg.on(68);
                match res {
                    1 => search = true,
                    2 | 7 => {
                        if res == 7 {
                            monitor = true;
                            persist = true;
                            s.hidden = false;
                            s.case = false;
                            s.path_mode = false;
                            s.regex = false;
                            s.sort = 0;
                            filters = true;
                            status = true;
                            button = false
                        }
                        cfg.apply(s);
                        interval = cfg.clock();
                        fan = cfg.on(options::FAN);
                        reload = true;
                        search = true
                    }
                    3 => help = false,
                    4 => {
                        monitor = !monitor;
                        reload = true
                    }
                    5 => {
                        persist = !persist;
                        reload = true
                    }
                    6 => {
                        s.hidden = !s.hidden;
                        reload = true
                    }
                    _ => (),
                }
                continue;
            }
            let mut action = menu.event(ev, keycode, width);
            if typ == 2
                && keycode == 0xff1b
                && !help
                && (scan.busy() || find.busy() || second.busy())
            {
                action = Some(8)
            }
            if action == Some(8) {
                scan.cancel();
                find.cancel();
                second.cancel();
                s.watch.reset(false);
                feedback = b"Cancelado. F5 para atualizar.";
                continue;
            }
            if typ == 4 && ev[1] == 3 && !help {
                let y = word(ev, 26);
                if (143..143 + 27 * rows).contains(&y) && top + (y - 143) / 27 < s.hits {
                    sel = top + (y - 143) / 27;
                    s.selection.explicit = false;
                    menu.open = None;
                    popup.show(s, sel, word(ev, 24), y, width, height, 13);
                    menu.row = 0;
                    continue;
                }
            }
            if typ == 4 && action.is_none() && ev[1] == 1 {
                let a = word(ev, 24);
                let b = word(ev, 26);
                if !help && (116..143).contains(&b) {
                    if let Some(&(_, _, id)) = cols[..col]
                        .iter()
                        .find(|&&(x, w, _)| (x + w).abs_diff(a + 3) < 6)
                    {
                        let j = id as usize - 1;
                        resize = Some((j, a, cfg.data[48 + j] as usize));
                        continue;
                    }
                    let Some(key) = cols.iter().rev().find(|c| c.0 <= a && c.1 > 0).map(|c| c.2)
                    else {
                        continue;
                    };
                    s.sort = if s.sort == key { -key } else { key };
                    search = true;
                    continue;
                } else if button && a >= right - 126 && (46..80).contains(&b) {
                    manual = false;
                    search = true;
                    continue;
                }
            }
            if let Some(id) = action {
                if id == 99 {
                    continue;
                }
                let stay =
                    help && panel == 16 && typ == 4 && word(ev, 26) >= 126 && menu.open.is_none();
                if !stay {
                    help = false
                }
                match id {
                    0 => {
                        if prefs {
                            run(e, &[b"/proc/self/exe\0"], false);
                            continue;
                        }
                        let mut root = [0; 4096];
                        put(&mut root, &s.path[..s.root]);
                        let mut arg = [0; 1040];
                        put(&mut arg, b"--exclude=");
                        put(&mut arg[10..], z(&s.exclude));
                        let mut args: [&[u8]; 6] =
                            [b"/proc/self/exe\0", &root, &arg, b"", b"", b""];
                        let mut num = 3;
                        if !persist {
                            args[num] = b"--private\0";
                            num += 1
                        }
                        if !monitor {
                            args[num] = b"--no-watch\0";
                            num += 1
                        }
                        if s.hidden {
                            args[num] = b"--hidden\0";
                            num += 1
                        }
                        run(e, &args[..num], false);
                    }
                    1 | 2 => {
                        ctrl = id == 2;
                    }
                    3 => reload = true,
                    4 => {
                        monitor = !monitor;
                        reload = true
                    }
                    5 => {
                        if s.exclude[0] == 0 {
                            persist = !persist;
                            reload = true
                        } else {
                            feedback = b"Cache desativado com exclusoes"
                        }
                    }
                    6 | 7 => quit(0),
                    10..=12 => {
                        if s.hits > 0 && !search && !reload {
                            if !s.selection.explicit {
                                s.selection.set(false);
                                s.selection.toggle(sel)
                            }
                            if s.selection.count(s.hits) == 0 {
                                feedback = b"Nenhum item selecionado";
                                continue;
                            }
                            if s.selection.count(s.hits) > 65536 / (s.root + 2) {
                                feedback = b"Selecao excede 64 KiB. Reduza a selecao.";
                                continue;
                            }
                            s.clip.begin(id);
                            s.results(&mut idx, s.top, false);
                            s.clip.own(&mut x);
                            feedback = if s.clip.bad {
                                b"Selecao excede 64 KiB. Reduza a selecao."
                            } else if id == 11 {
                                b"Recortado. Cole no gerenciador de arquivos."
                            } else {
                                b"Copiado para a area de transferencia."
                            };
                        }
                    }
                    13 | 14 => s.selection.set(id == 13),
                    15 => {
                        if !s.selection.explicit {
                            s.selection.set(false);
                            if s.hits > 0 {
                                s.selection.toggle(sel)
                            }
                        }
                        s.selection.all = !s.selection.all
                    }
                    16 | 40 | 43 => {
                        help = true;
                        panel = id
                    }
                    20 => status = !status,
                    21 => {
                        filters = !filters;
                        s.filter = 0;
                        search = true
                    }
                    22 => button = !button,
                    23 => {
                        s.hidden = !s.hidden;
                        reload = true
                    }
                    24 => {
                        s.sort = 0;
                        search = true
                    }
                    25 => {
                        extension = !extension;
                        cfg.toggle(68)
                    }
                    26..=29 => cfg.toggle(64 + [1, 5, 2, 3][id - 26]),
                    30 => {
                        s.path_mode = !s.path_mode;
                        search = true
                    }
                    31 => {
                        s.case = !s.case;
                        search = true
                    }
                    32 => {
                        s.regex = !s.regex;
                        search = true
                    }
                    33 => {
                        manual = false;
                        input[0] = 0;
                        search = true
                    }
                    41 | 42 => {
                        run(
                            e,
                            &[
                                b"/usr/bin/xdg-open\0",
                                if id == 41 {
                                    b"https://github.com/FelipeSeiji/nitrosearch-ultra-lite\0"
                                } else {
                                    b"https://github.com/FelipeSeiji/nitrosearch-ultra-lite/issues\0"
                                },
                            ],
                            false,
                        );
                    }
                    _ => (),
                }
                if id != 1 && id != 2 {
                    continue;
                }
            }
            let key = if action.is_some() {
                0xff0d
            } else {
                match ev[0] & 127 {
                    0 => die(b"Erro X11. Confira a fonte 9x15.\n"),
                    22 => {
                        width = word(ev, 20);
                        height = word(ev, 22);
                        continue;
                    }
                    2 => {
                        let k = x.keys[ev[1] as usize];
                        if word(ev, 28) & 1 != 0 && k[1] != 0 {
                            k[1]
                        } else {
                            k[0]
                        }
                    }
                    5 => {
                        drag = None;
                        continue;
                    }
                    6 if drag.is_some() && limit > 0 => {
                        let y = word(ev, 26) as i16 as isize;
                        let pos =
                            (y - 143 - drag.unwrap() as isize).clamp(0, travel as isize) as usize;
                        top = (pos * limit + travel / 2) / travel;
                        sel = top;
                        continue;
                    }
                    4 => {
                        let a = word(ev, 24);
                        let b = word(ev, 26);
                        if (46..80).contains(&b) {
                            focus_list = false
                        }
                        if help {
                            help = false;
                            continue;
                        }
                        if ev[1] == 1
                            && limit > 0
                            && a >= right - 16
                            && (143..143 + track).contains(&b)
                        {
                            if b < start {
                                top = top.saturating_sub(rows);
                                sel = top
                            } else if b >= start + thumb {
                                top = (top + rows).min(limit);
                                sel = top
                            } else {
                                drag = Some(b - start)
                            }
                            last.1 = usize::MAX;
                            continue;
                        }
                        match ev[1] {
                            1 if width >= 500
                                && (9..36).contains(&b)
                                && (right - 263..right - 148).contains(&a) =>
                            {
                                0xffbf
                            }
                            4 => {
                                sel = sel.saturating_sub(3);
                                continue;
                            }
                            5 => {
                                sel += 3;
                                continue;
                            }
                            1 if filters && (90..115).contains(&b) && (16..772).contains(&a) => {
                                s.filter = ((a - 16) / 108) as u8;
                                search = true;
                                continue;
                            }
                            1 if b < 37 && a >= right - 138 => 0xffc2,
                            1 if (143..143 + 27 * rows).contains(&b) => {
                                focus_list = true;
                                let pos = top + (b - 143) / 27;
                                if pos >= s.hits {
                                    continue;
                                }
                                if word(ev, 28) & 1 != 0 {
                                    s.selection.set(false);
                                    s.selection.range = (sel.min(pos), sel.max(pos) + 1);
                                    sel = pos;
                                    continue;
                                }
                                if ctrl {
                                    if !s.selection.explicit {
                                        s.selection.set(false);
                                        if sel != pos {
                                            s.selection.toggle(sel)
                                        }
                                    }
                                    s.selection.toggle(pos);
                                    sel = pos;
                                    continue;
                                }
                                s.selection.explicit = false;
                                sel = pos;
                                let time = long(ev, 4);
                                let open = last.1 == pos && time.wrapping_sub(last.0) < 380;
                                last = (time, pos);
                                if open || cfg.on(options::CLICK) {
                                    ctrl |= cfg.on(options::DOUBLE)
                                        && cols
                                            .iter()
                                            .any(|&(l, w, id)| id == 2 && (l..l + w).contains(&a));
                                    0xff0d
                                } else {
                                    continue;
                                }
                            }
                            _ => continue,
                        }
                    }
                    _ => continue,
                }
            };
            last.1 = usize::MAX;
            let l = z(&input).len();
            if key == 0xffbf {
                help = !help;
                continue;
            }
            if help {
                help = false;
                continue;
            }
            if matches!(key, 0xff50..=0xff57) {
                s.selection.explicit = false
            }
            match key {
                0xff1b => {
                    if l == 0 {
                        if cfg.on(options::ESC) {
                            x.minimize();
                            continue;
                        }
                        quit(0)
                    }
                    manual = false;
                    input[0] = 0;
                    search = true
                }
                0xff08 if l > 0 => {
                    let mut n = l - 1;
                    while n > 0 && input[n] & 192 == 128 {
                        n -= 1
                    }
                    input[n] = 0;
                    manual = cfg.on(options::MANUAL);
                    search = !manual
                }
                0xffc2 => reload = true,
                104 if ctrl => {
                    s.hidden = !s.hidden;
                    reload = true
                }
                0xff09 => {
                    s.filter = (s.filter + 1) % 7;
                    search = true
                }
                0xff52 => sel = sel.saturating_sub(1),
                0xff54 => sel += 1,
                0xff55 => sel = sel.saturating_sub(rows),
                0xff56 => sel += rows,
                0xff50 => sel = 0,
                0xff57 => sel = s.hits.saturating_sub(1),
                0xff0d | 0xff8d if manual => {
                    manual = false;
                    search = true
                }
                0xff0d | 0xff8d
                    if !search
                        && !reload
                        && sel < s.hits
                        && (s.top..s.top + PAGE).contains(&sel) =>
                {
                    let mut path = [0u8; 4096];
                    put(&mut path, z(&s.rows[s.offsets[sel - s.top]..]));
                    if ctrl {
                        let cut = z(&path).iter().rposition(|&b| b == 47).unwrap();
                        path[cut.max(1)] = 0
                    }
                    let mut st = [0u64; 18];
                    if cfg.on(options::LAUNCH)
                        && sys(6, p(&path), st.as_mut_ptr() as usize, 0) == 0
                        && st[3] & 0xf012 == 0x8000
                        && (st[3] >> 32 == sys(102, 0, 0, 0) as u64 || st[3] >> 32 == 0)
                        && z(&path).ends_with(b".desktop")
                        && sys(21, p(&path), 1, 0) == 0
                    {
                        run(e, &[b"/usr/bin/gio\0", b"launch\0", &path], false);
                    } else {
                        run(e, &[b"/usr/bin/xdg-open\0", &path], false);
                    }
                    match cfg.data[12] {
                        1 => x.minimize(),
                        2 => quit(0),
                        _ => (),
                    }
                }
                32..=126 | 160..=255 if !ctrl && l + 2 < input.len() => {
                    let n = char::from_u32(key)
                        .unwrap()
                        .encode_utf8(&mut input[l..])
                        .len();
                    input[l + n] = 0;
                    manual = cfg.on(options::MANUAL);
                    search = !manual
                }
                _ => (),
            }
        }
        if !scan.busy() && !find.busy() && !second.busy() {
            while sys(61, usize::MAX, 0, 1) > 0 {}
        }
    }
}
