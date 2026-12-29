use super::*;
pub const LIGHT: usize = 0;
pub const CLICK: usize = 1;
pub const HILITE: usize = 2;
pub const HINT: usize = 3;
pub const HIDE: usize = 4;
pub const AUTOCASE: usize = 5;
pub const AUTOPATH: usize = 6;
pub const BINARY: usize = 7;
pub const RESTORE: usize = 8;
pub const MANUAL: usize = 9;
pub const ESC: usize = 10;
pub const LAUNCH: usize = 11;
pub const AFTER: usize = 12;
pub const SAME: usize = 13;
pub const FAN: usize = 14;
pub const SCAN: usize = 15;
pub const ICONS: usize = 16;
pub const DOUBLE: usize = 17;
pub const ROWS: [&str; 18] = [
    "Tema claro",
    "Abrir com um clique",
    "Destacar correspondências",
    "Dicas ao passar o mouse",
    "Ocultar lista sem consulta",
    "Maiúsculas automáticas",
    "Detectar caminhos",
    "Unidades binárias (KiB)",
    "Restaurar janela e ordem",
    "Pesquisar só com Enter",
    "Esc minimiza a janela",
    "Executar .desktop confiável",
    "Depois de abrir",
    "Mesmo sistema de arquivos",
    "Tentar fanotify",
    "Revisar índice ao iniciar",
    "Ícones de categoria",
    "Duplo clique abre pasta",
];
pub const LABELS: [&str; 6] = ["Nome", "Local", "Tamanho", "Modificado", "Extensão", "Tipo"];
pub const TABS: [&str; 4] = ["Geral", "Índice", "Filtros", "Colunas"];
pub struct Settings {
    pub data: [u8; 8192],
    path: [u8; 4096],
    pub tab: usize,
    pub dirty: bool,
    pub edit: usize,
    pub field: [u8; 2048],
    pub fail: bool,
}
impl Settings {
    pub fn new(home: &[u8]) -> Self {
        let mut a = Self {
            data: [0; 8192],
            path: [0; 4096],
            tab: 0,
            dirty: false,
            edit: 0,
            field: [0; 2048],
            fail: false,
        };
        a.reset();
        a.dirty = false;
        let h = z(home);
        if h.len() > 4000 || !h.starts_with(b"/") {
            return a;
        }
        put(&mut a.path, h);
        put(
            &mut a.path[h.len()..],
            b"/.config/nitrosearch-ultra-lite/settings06",
        );
        let fd = sys(2, p(&a.path), 0xa0800, 0);
        if fd >= 0 {
            let mut raw = [0; 8192];
            let r = read(fd as usize, &mut raw);
            sys(3, fd as usize, 0, 0);
            if r == 8192
                && &raw[8184..] == b"NITRO006"
                && (1..=6).all(|id| raw[40..46].contains(&id))
                && raw[64] == 1
                && raw[30] as i8 >= -6
                && raw[30] as i8 <= 6
            {
                a.data = raw
            }
        }
        a
    }
    pub fn reset(&mut self) {
        self.data.fill(0);
        self.data[8184..].copy_from_slice(b"NITRO006");
        for i in [2, 3, 7, 8, 15, 16, 20, 21, 22, 23] {
            self.data[i] = 1
        }
        self.data[40..46].copy_from_slice(&[1, 2, 5, 6, 3, 4]);
        self.data[64..70].copy_from_slice(&[1, 1, 1, 1, 0, 0]);
        self.data[48..54].copy_from_slice(&[32, 30, 13, 14, 9, 18]);
        self.data[56..58].copy_from_slice(&60u16.to_le_bytes());
        self.dirty = true
    }
    pub fn save(&mut self) {
        if !self.dirty || self.path[0] == 0 {
            return;
        }
        self.dirty = false;
        let mut tmp = self.path;
        let n = z(&tmp).len();
        for i in 0..n {
            if tmp[i] == 47 && i > 0 && i + 45 >= n {
                tmp[i] = 0;
                sys(83, p(&tmp), 0o700, 0);
                tmp[i] = 47
            }
        }
        let mut d = [0; 16];
        tmp[n] = 46;
        put(&mut tmp[n + 1..], number(sys(39, 0, 0, 0) as usize, &mut d));
        let f = sys(2, p(&tmp), 0x800c1, 0o600);
        self.fail = true;
        if f < 0 {
            return;
        }
        let ok = sys(1, f as usize, p(&self.data), self.data.len()) == 8192;
        sys(3, f as usize, 0, 0);
        if ok && sys(82, p(&tmp), p(&self.path), 0) == 0 {
            self.fail = false
        } else {
            sys(87, p(&tmp), 0, 0);
        }
    }
    pub fn on(&self, i: usize) -> bool {
        self.data[i] != 0
    }
    pub fn toggle(&mut self, i: usize) {
        self.data[i] = if i == AFTER {
            self.data[i].wrapping_add(1) % 3
        } else {
            (!self.on(i)) as u8
        };
        self.dirty = true
    }
    pub fn clock(&self) -> usize {
        word(&self.data, 56).clamp(2, 65535)
    }
    pub fn dims(&self) -> (usize, usize) {
        if self.on(RESTORE) && word(&self.data, 32) > 0 {
            (
                word(&self.data, 32).clamp(670, 4000),
                word(&self.data, 34).clamp(450, 2400),
            )
        } else {
            (960, 580)
        }
    }
    pub fn set16(&mut self, i: usize, n: usize) {
        self.data[i..i + 2].copy_from_slice(&(n as u16).to_le_bytes());
        self.dirty = true
    }
    pub fn slot(&self, i: usize) -> &[u8] {
        let (a, b) = bounds(i);
        z(&self.data[a..b - 1])
    }
    pub fn begin(&mut self, id: usize) {
        self.edit = id;
        self.field.fill(0);
        if id == 3 {
            let mut d = [0; 16];
            let n = self.clock();
            put(&mut self.field, number(n, &mut d))
        } else {
            let (a, b) = bounds(id);
            put(&mut self.field, z(&self.data[a..b - 1]))
        }
    }
    pub fn commit(&mut self) -> bool {
        let id = self.edit;
        let v = z(&self.field);
        if id == 3 {
            let Some(n) = query::number(v) else {
                return false;
            };
            if !(2..=65535).contains(&n) {
                return false;
            }
            self.set16(56, n as usize)
        } else {
            let (a, b) = bounds(id);
            if v.len() >= b - a {
                return false;
            }
            if id == 1 && !v.is_empty() {
                for item in v.split(|&x| x == 59) {
                    let path = item.split(|&c| c == 124).next().unwrap();
                    if !path.starts_with(b"/") {
                        return false;
                    }
                    let mut name = [0; 2048];
                    put(&mut name, path);
                    let f = sys(2, p(&name), 0x90000, 0);
                    if f < 0 {
                        return false;
                    }
                    sys(3, f as usize, 0, 0);
                }
            }
            if id >= 4
                && !v.is_empty()
                && !v
                    .iter()
                    .position(|&c| c == 61)
                    .is_some_and(|i| i > 0 && i + 1 < v.len())
            {
                return false;
            }
            self.data[a..b].fill(0);
            put(&mut self.data[a..b], v)
        }
        self.edit = 0;
        self.dirty = true;
        true
    }
    pub fn draw(&self, x: &mut X, w: usize, h: usize, monitor: bool, persist: bool, hidden: bool) {
        x.rect(0, 37, w, h.saturating_sub(37), BG);
        for (i, t) in TABS.iter().enumerate() {
            let on = i == self.tab;
            let a = 18 + i * 132;
            x.rect(a, 50, 124, 30, if on { GREEN } else { BAR });
            label(x, a + 12, 71, t.as_bytes(), if on { BG } else { FG }, 12)
        }
        x.label(w.saturating_sub(106), 70, b"Esc voltar", DIM, 10);
        if self.edit != 0 {
            let hint = match self.edit {
                1 => "Pastas absolutas separadas por ;  |local limita ao dispositivo",
                2 => "Exclusões separadas por ;  Ex.: *.tmp;target;regex:^cache",
                3 => "Intervalo em segundos (2 a 65535)",
                _ => "Atalho=consulta   Ex.: notas=ext:pdf dm:thisyear",
            };
            label(x, 24, 122, hint.as_bytes(), FG, 90);
            x.rect(20, 145, w.saturating_sub(40), 40, BAR);
            let a = z(&self.field);
            label(
                x,
                32,
                171,
                &a[a.len().saturating_sub(w.saturating_sub(90) / 9)..],
                GREEN,
                180,
            );
            x.label(
                24,
                224,
                b"Enter salvar     Ctrl+U limpar     Esc cancelar",
                DIM,
                70,
            );
            if self.fail {
                label(
                    x,
                    24,
                    260,
                    "Confira o formato e se as pastas existem.".as_bytes(),
                    0xffb889,
                    70,
                )
            }
            return;
        }
        match self.tab {
            0 => {
                for (i, t) in ROWS.iter().enumerate() {
                    let a = 24 + (i / 9) * (w / 2);
                    let y = 114 + i % 9 * 31;
                    x.rect(a, y - 12, 12, 12, if self.on(i) { GREEN } else { 0x475669 });
                    label(x, a + 25, y, t.as_bytes(), FG, 29);
                    if i == AFTER {
                        x.label(
                            a + 194,
                            y,
                            match self.data[i] {
                                1 => b"Minimizar",
                                2 => b"Sair",
                                _ => b"Manter",
                            },
                            GREEN,
                            10,
                        )
                    }
                }
            }
            1 => {
                for (i, t) in ["Pastas", "Exclusões", "Intervalo"].iter().enumerate() {
                    let y = 100 + i * 48;
                    x.rect(20, y, w.saturating_sub(40), 38, BAR);
                    label(x, 31, y + 24, t.as_bytes(), GREEN, 13);
                    if i < 2 {
                        let v = self.slot(i + 1);
                        label(
                            x,
                            157,
                            y + 24,
                            if v.is_empty() {
                                if i == 0 {
                                    b"Pasta pessoal"
                                } else {
                                    b"Nenhuma"
                                }
                            } else {
                                v
                            },
                            FG,
                            w.saturating_sub(204) / 9,
                        )
                    } else {
                        let mut d = [0; 16];
                        x.label(157, y + 24, number(self.clock(), &mut d), FG, 6);
                        x.label(219, y + 24, b"segundos", DIM, 10)
                    }
                }
                for (i, (t, active)) in [
                    ("Monitoramento", monitor),
                    ("Salvar índice", persist),
                    ("Incluir ocultos", hidden),
                ]
                .iter()
                .enumerate()
                {
                    let y = 270 + i * 32;
                    x.rect(25, y - 11, 12, 12, if *active { GREEN } else { 0x475669 });
                    label(x, 50, y, t.as_bytes(), FG, 42)
                }
            }
            2 => {
                for i in 0..8 {
                    let y = 94 + i * 34;
                    let val = self.slot(4 + i);
                    x.rect(20, y, w.saturating_sub(40), 30, BAR);
                    x.label(34, y + 20, &[49 + i as u8], GREEN, 1);
                    label(
                        x,
                        62,
                        y + 20,
                        if val.is_empty() {
                            b"+ Criar filtro"
                        } else {
                            val
                        },
                        FG,
                        w.saturating_sub(110) / 9,
                    )
                }
                label(
                    x,
                    24,
                    392,
                    "Clique para editar. Digite o atalho seguido de : na pesquisa.".as_bytes(),
                    DIM,
                    85,
                )
            }
            _ => {
                for i in 0..6 {
                    let y = 98 + 42 * i;
                    let j = self.data[40 + i] as usize - 1;
                    x.rect(
                        22,
                        y,
                        12,
                        12,
                        if self.on(64 + j) { GREEN } else { 0x475669 },
                    );
                    label(x, 52, y + 12, LABELS[j].as_bytes(), FG, 18);
                    x.label(240, y + 12, b"<     >      -     +", GREEN, 25);
                    let mut d = [0; 16];
                    x.label(
                        472,
                        y + 12,
                        number(self.data[48 + j] as usize, &mut d),
                        DIM,
                        4,
                    )
                }
                label(
                    x,
                    22,
                    367,
                    "Clique para mostrar, mover ou ajustar a largura de uma coluna.".as_bytes(),
                    FG,
                    82,
                )
            }
        }
        x.label(24, h.saturating_sub(28), b"Restaurar padroes", GREEN, 22);
        x.label(
            w.saturating_sub(148),
            h.saturating_sub(28),
            b"Concluir",
            GREEN,
            12,
        );
    }
}
fn bounds(i: usize) -> (usize, usize) {
    match i {
        1 => (128, 2176),
        2 => (2176, 3200),
        _ => (3200 + (i - 4) * 600, 3800 + (i - 4) * 600),
    }
}
impl Settings {
    pub fn event(&mut self, ev: &[u8], key: u32, w: usize, h: usize) -> usize {
        let a = word(ev, 24);
        let b = word(ev, 26);
        if self.edit != 0 {
            if ev[0] & 127 != 2 {
                return 0;
            }
            let l = z(&self.field).len();
            match key {
                0xff1b => self.edit = 0,
                0xff0d => {
                    let id = self.edit;
                    if self.commit() {
                        return if id <= 3 { 2 } else { 1 };
                    }
                    self.fail = true
                }
                117 if word(ev, 28) & 4 != 0 => self.field[0] = 0,
                0xff08 if l > 0 => {
                    let mut i = l - 1;
                    while i > 0 && self.field[i] & 192 == 128 {
                        i -= 1
                    }
                    self.field[i] = 0
                }
                32..=126 | 160..=255 if l + 2 < 2048 => {
                    let n = char::from_u32(key)
                        .unwrap()
                        .encode_utf8(&mut self.field[l..])
                        .len();
                    self.field[l + n] = 0
                }
                _ => (),
            }
            return 0;
        }
        if ev[0] & 127 == 2 {
            return if key == 0xff1b { 3 } else { 0 };
        }
        if (50..80).contains(&b) && (18..546).contains(&a) {
            self.tab = (a - 18) / 132
        } else if b >= h.saturating_sub(49) {
            if a < 200 {
                self.reset();
                return 7;
            }
            return 3;
        } else {
            match self.tab {
                0 if (94..373).contains(&b) => {
                    let id = (b - 94) / 31 + if a >= w / 2 { 9 } else { 0 };
                    self.toggle(id);
                    return if id == SAME || id == FAN { 2 } else { 1 };
                }
                1 if (100..244).contains(&b) => self.begin(1 + (b - 100) / 48),
                1 if (250..346).contains(&b) => return 4 + (b - 250) / 32,
                2 if (94..366).contains(&b) => self.begin(4 + (b - 94) / 34),
                3 if (90..342).contains(&b) => {
                    let i = (b - 90) / 42;
                    let j = self.data[40 + i] as usize - 1;
                    match a {
                        0..=215 if j > 0 => self.toggle(64 + j),
                        216..=268 if i > 0 => self.data.swap(40 + i, 39 + i),
                        269..=330 if i < 5 => self.data.swap(40 + i, 41 + i),
                        331..=384 => self.data[48 + j] = self.data[48 + j].saturating_sub(2).max(5),
                        385..=450 => {
                            self.data[48 + j] = self.data[48 + j].saturating_add(2).min(99)
                        }
                        _ => (),
                    }
                    self.dirty = true
                }
                _ => (),
            }
        }
        0
    }
    pub fn apply(&self, s: &mut Search) {
        put(&mut s.extra, self.slot(1));
        put(&mut s.exclude, self.slot(2));
        s.onefs = self.on(SAME)
    }
}
