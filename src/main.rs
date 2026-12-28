#![no_std]
#![no_main]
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
    fn connect(e: *const *const i8, scratch: &mut [u8]) -> Self {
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
        x.request(
            1,
            &[
                w,
                root,
                0,
                pair(800, 510),
                pair(0, 1),
                0,
                2 | 2048,
                BG,
                1 | 4 | 32768 | 131072,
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
    fn color(&mut self, c: u32) {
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
// Flat depth-first stream: length, type, basename. A zero length ends a directory.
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
};
impl Search {
    fn accept(&mut self, base: usize, name: &[u8], k: u8) {
        if self.filter != 0 && self.filter != k {
            return;
        }
        if self.query[0] != 0 {
            let mut norm = [0; 256];
            let size = convert(name, &mut norm, true);
            let text = &norm[..size];
            for t in z(&self.query)
                .split(|&v| v == 32 || v == 9)
                .filter(|t| !t.is_empty())
            {
                if t.starts_with(b"ext:") && t.len() > 4 {
                    if k == 1
                        || text.len() < t.len() - 3
                        || !text.ends_with(&t[4..])
                        || text[text.len() - t.len() + 3] != 46
                    {
                        return;
                    }
                } else if !text.windows(t.len()).any(|w| w == t) {
                    return;
                }
            }
        }
        let pos = self.hits;
        self.hits += 1;
        if self.cli {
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
            self.types[pos - self.top] = k;
        }
    }
    fn walk(&mut self, fd: usize, depth: usize, base: usize, idx: &mut Index) {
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
                if name == b"." || name == b".." || (!self.hidden && name[0] == 46) {
                    continue;
                }
                if name.len() > 255 || base + name.len() + 1 >= 4096 {
                    self.errors += 1;
                    continue;
                }
                let folder = if entry[18] == 0 {
                    let mut stat = [0u64; 18];
                    call(262, fd, p(&entry[19..]), stat.as_mut_ptr() as usize, 256, 0) == 0
                        && stat[3] & 0xf000 == 0x4000
                } else {
                    entry[18] == 4
                };
                let k = if folder { 1 } else { kind(name) };
                self.total += 1;
                if self.cli {
                    self.accept(base, name, k)
                } else {
                    idx.add(&[name.len() as u8, k]);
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
        let fd = sys(2, p(b".\0"), 65536, 0);
        if fd < 0 {
            die(b"Pasta inacessivel\n")
        }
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
        let mut base = self.root;
        let mut name = [0; 256];
        while let Some(len) = idx.byte() {
            if len == 0 {
                base = self.path[..base - 1]
                    .iter()
                    .rposition(|&v| v == 47)
                    .unwrap()
                    + 1;
                continue;
            }
            let k = idx.byte().unwrap();
            let s = &mut name[..len as usize];
            for b in s.iter_mut() {
                *b = idx.byte().unwrap()
            }
            self.accept(base, s, k);
            if k == 1 {
                put(&mut self.path[base..], s);
                base += s.len();
                self.path[base] = 47;
                base += 1
            }
        }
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
#[no_mangle]
unsafe extern "C" fn start(stack: *const usize) -> ! {
    let argc = *stack;
    let e = stack.add(argc + 2) as *const *const i8;
    let s = &mut *addr_of_mut!(SEARCH);
    let mut dir = env(e, b"HOME=");
    let mut input = [0; 1024];
    let mut q = false;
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
            b"--cli" => s.cli = true,
            b"--hidden" => s.hidden = true,
            b"-q" => q = true,
            b"--help" => {
                send(
                    1,
                    b"nitrosearch-ultra-lite [--cli] [--hidden] [-q 'termos ext:pdf'] [pasta]\n",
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
    convert(z(&input), &mut s.query, true);
    let mut idx = Index {
        fd: 0,
        buf: [0; 4096],
        at: 0,
        end: 0,
    };
    if s.cli {
        s.build(&mut idx);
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
    let mut x = X::connect(e, &mut idx.buf);
    let (mut width, mut height, mut sel, mut top) = (800usize, 510usize, 0usize, 0usize);
    let mut reload = true;
    let mut search = true;
    let mut last = (0u32, usize::MAX);
    let mut events = [0; 2048];
    let mut digits = [0; 16];
    loop {
        let rows = (height.saturating_sub(173) / 27).clamp(1, PAGE);
        if reload {
            x.rect(0, 0, width, height, BG);
            x.label(
                20,
                38,
                b"NitroSearch Ultra Lite   /   Lendo pastas...",
                GREEN,
                50,
            );
            x.flush();
            s.build(&mut idx);
            reload = false;
            search = true
        }
        if search {
            s.query.fill(0);
            convert(z(&input), &mut s.query, true);
            s.find(&mut idx, 0);
            sel = 0;
            top = 0;
            search = false;
            last.1 = usize::MAX
        }
        sel = sel.min(s.hits.saturating_sub(1));
        top = top.min(sel).max((sel + 1).saturating_sub(rows));
        if top < s.top || top + rows > s.top + PAGE {
            let offset = if top < s.top {
                top.saturating_sub(PAGE - rows)
            } else {
                top
            };
            s.find(&mut idx, offset)
        }
        x.rect(0, 0, width, height, BG);
        x.rect(16, 14, 4, 17, GREEN);
        x.label(30, 28, b"NitroSearch", FG, 12);
        x.label(146, 28, b"ULTRA LITE", GREEN, 10);
        label(
            &mut x,
            256,
            28,
            &s.path[..s.root],
            DIM,
            width.saturating_sub(406) / 9,
        );
        let right = width.max(160);
        x.rect(right - 138, 9, 122, 27, BAR);
        x.label(right - 130, 28, b"Atualizar F5", GREEN, 12);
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
            let cap = (width.saturating_sub(80) / 9).min(240);
            x.label(50, 68, &text[n.saturating_sub(cap)..n], FG, cap)
        }
        for (i, t) in TABS.iter().enumerate() {
            let active = s.filter as usize == i;
            x.rect(16 + i * 108, 90, 102, 25, if active { GREEN } else { BAR });
            x.label(22 + i * 108, 108, t, if active { BG } else { FG }, 11)
        }
        let split = width * 42 / 100;
        x.label(24, 135, b"NOME", DIM, 5);
        x.label(split, 135, b"LOCAL", DIM, 5);
        x.label(
            right - 210.min(right),
            135,
            number(s.hits, &mut digits),
            GREEN,
            10,
        );
        x.label(right - 120, 135, b"de", DIM, 2);
        x.label(right - 90, 135, number(s.total, &mut digits), FG, 10);
        for row in 0..rows.min(s.hits.saturating_sub(top)) {
            let i = top + row - s.top;
            let path = z(&s.rows[s.offsets[i]..s.offsets[i + 1]]);
            let cut = path.iter().rposition(|&b| b == 47).unwrap();
            let y = 143 + 27 * row;
            if top + row == sel {
                x.rect(16, y, width.saturating_sub(32), 27, 0x28444b);
                x.rect(16, y, 3, 27, GREEN)
            }
            let folder = s.types[i] == 1;
            x.rect(
                27,
                y + 9,
                if folder { 14 } else { 9 },
                10,
                if folder { 0xffce89 } else { 0x94bcfa },
            );
            if folder {
                x.rect(27, y + 7, 6, 3, 0xffce89)
            }
            label(
                &mut x,
                51,
                y + 19,
                &path[cut + 1..],
                FG,
                split.saturating_sub(63) / 9,
            );
            label(
                &mut x,
                split,
                y + 19,
                if cut < s.root {
                    b"."
                } else {
                    &path[s.root..cut]
                },
                DIM,
                width.saturating_sub(split + 19) / 9,
            )
        }
        if s.hits == 0 {
            x.label(28, 175, b"Nenhum resultado", DIM, 20)
        }
        let y = height.max(30) - 30;
        x.rect(0, y, width, 30, BAR);
        x.label(
            18,
            y + 20,
            b"Enter Abrir   Ctrl+Enter Pasta   Tab Filtro   Esc Limpar/sair   Ctrl+H",
            DIM,
            71,
        );
        x.label(
            658,
            y + 20,
            if s.hidden { b"Visiveis" } else { b"Ocultos" },
            GREEN,
            9,
        );
        if s.errors > 0 {
            x.label(740, y + 20, b"Parcial", 0xffbc89, 7)
        }
        x.flush();
        let n = read(x.fd, &mut events);
        if n <= 0 {
            quit(0)
        }
        let len = (n as usize).next_multiple_of(32);
        exact(x.fd, &mut events[n as usize..len]);
        for ev in events[..len].chunks_exact(32) {
            let ctrl = word(ev, 28) & 4 != 0;
            let key = match ev[0] & 127 {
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
                4 => {
                    let a = word(ev, 24);
                    let b = word(ev, 26);
                    match ev[1] {
                        4 => {
                            sel = sel.saturating_sub(3);
                            continue;
                        }
                        5 => {
                            sel += 3;
                            continue;
                        }
                        1 if (90..115).contains(&b) && (16..772).contains(&a) => {
                            s.filter = ((a - 16) / 108) as u8;
                            search = true;
                            continue;
                        }
                        1 if b < 37 && a >= right - 138 => 0xffc2,
                        1 if (143..143 + 27 * rows).contains(&b) => {
                            let pos = top + (b - 143) / 27;
                            if pos >= s.hits {
                                continue;
                            }
                            sel = pos;
                            let time = long(ev, 4);
                            let open = last.1 == pos && time.wrapping_sub(last.0) < 380;
                            last = (time, pos);
                            if open {
                                0xff0d
                            } else {
                                continue;
                            }
                        }
                        _ => continue,
                    }
                }
                _ => continue,
            };
            last.1 = usize::MAX;
            let l = z(&input).len();
            match key {
                0xff1b => {
                    if l == 0 {
                        quit(0)
                    }
                    input[0] = 0;
                    search = true
                }
                0xff08 if l > 0 => {
                    let mut n = l - 1;
                    while n > 0 && input[n] & 192 == 128 {
                        n -= 1
                    }
                    input[n] = 0;
                    search = true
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
                    run(e, &[b"/usr/bin/xdg-open\0", &path], false);
                }
                32..=126 | 160..=255 if !ctrl && l + 2 < input.len() => {
                    let n = char::from_u32(key)
                        .unwrap()
                        .encode_utf8(&mut input[l..])
                        .len();
                    input[l + n] = 0;
                    search = true
                }
                _ => (),
            }
        }
        while sys(61, usize::MAX, 0, 1) > 0 {}
    }
}
