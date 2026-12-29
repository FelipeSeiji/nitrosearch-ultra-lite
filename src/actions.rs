use super::*;
const ITEMS: [&str; 12] = [
    "Abrir",
    "Abrir pasta",
    "Abrir com...",
    "Copiar",
    "Recortar",
    "Copiar nome",
    "Copiar local",
    "Copiar caminho completo",
    "Propriedades",
    "Prévia de texto",
    "Mover para a lixeira",
    "Excluir permanentemente",
];
pub struct Popup {
    pub mode: usize,
    path: [u8; 4096],
    field: [u8; 2048],
    stat: [u64; 18],
    left: usize,
    top: usize,
}
impl Popup {
    pub fn new() -> Self {
        Self {
            mode: 0,
            path: [0; 4096],
            field: [0; 2048],
            stat: [0; 18],
            left: 0,
            top: 0,
        }
    }
    pub fn show(
        &mut self,
        s: &Search,
        sel: usize,
        a: usize,
        b: usize,
        w: usize,
        h: usize,
        id: usize,
    ) {
        if sel >= s.hits || !(s.top..s.top + PAGE).contains(&sel) {
            return;
        }
        put(&mut self.path, z(&s.rows[s.offsets[sel - s.top]..]));
        if sys(6, p(&self.path), self.stat.as_mut_ptr() as usize, 0) != 0 {
            return;
        }
        self.left = a.min(w.saturating_sub(288));
        self.top = b.min(h.saturating_sub(346));
        self.mode = id;
        self.field.fill(0);
        if id == 10 {
            self.preview()
        }
    }
    fn preview(&mut self) {
        if self.stat[3] & 0xf000 != 0x8000 {
            return;
        }
        let f = sys(2, p(&self.path), 0xa0800, 0);
        if f < 0 {
            return;
        }
        let mut st = [0u64; 18];
        if sys(5, f as usize, st.as_mut_ptr() as usize, 0) == 0 && st[..2] == self.stat[..2] {
            let n = read(f as usize, &mut self.field[..2047]);
            if n < 0 || self.field[..n.max(0) as usize].contains(&0) {
                self.field.fill(0)
            }
        }
        sys(3, f as usize, 0, 0);
    }
    pub fn draw(&self, x: &mut X, w: usize, h: usize) {
        let id = self.mode;
        if id == 0 {
            return;
        }
        if id == 13 {
            x.rect(self.left, self.top, 280, 336, BAR);
            for (i, item) in ITEMS.iter().enumerate() {
                label(
                    x,
                    self.left + 16,
                    self.top + 19 + i * 28,
                    item.as_bytes(),
                    if i >= 10 { 0xfa926d } else { FG },
                    28,
                )
            }
            return;
        }
        let a = w.saturating_sub(640) / 2;
        let b = h.saturating_sub(330) / 2;
        let cap = w.min(640).saturating_sub(50) / 9;
        x.rect(a, b, 640, 330, BAR);
        label(x, a + 24, b + 32, ITEMS[id - 1].as_bytes(), GREEN, cap);
        let path = z(&self.path);
        label(
            x,
            a + 24,
            b + 66,
            &path[path.len().saturating_sub(cap)..],
            FG,
            cap,
        );
        match id {
            9 => {
                let mut d = [0; 16];
                x.label(
                    a + 24,
                    b + 110,
                    mime::get(path, self.stat[3] & 0xf000 == 0x4000),
                    FG,
                    cap,
                );
                x.label(
                    a + 24,
                    b + 146,
                    number(self.stat[6] as usize, &mut d),
                    FG,
                    18,
                );
                x.label(a + 202, b + 146, b"bytes", DIM, 6);
                x.label(a + 24, b + 182, b"Modificado (UTC)", DIM, 20);
                x.label(a + 202, b + 182, &date(self.stat[11] as i64), FG, 10)
            }
            10 => {
                if self.field[0] == 0 {
                    x.label(
                        a + 24,
                        b + 110,
                        b"Arquivo vazio ou sem previa de texto",
                        DIM,
                        cap,
                    )
                } else {
                    for (i, line) in z(&self.field).split(|&c| c == 10).take(9).enumerate() {
                        label(x, a + 24, b + 105 + 20 * i, line, FG, cap)
                    }
                }
            }
            3 => {
                x.label(
                    a + 24,
                    b + 120,
                    b"Caminho absoluto do programa, sem argumentos",
                    DIM,
                    cap,
                );
                label(x, a + 24, b + 154, z(&self.field), FG, cap)
            }
            _ => {
                let n = path.iter().rposition(|&c| c == 47).unwrap();
                label(x, a + 24, b + 112, &path[n + 1..], FG, cap);
                x.label(
                    a + 24,
                    b + 166,
                    if id == 12 {
                        b"Sem desfazer. Apenas arquivos, links e pastas vazias."
                    } else {
                        b"Mover este item para a lixeira?"
                    },
                    0xfa926d,
                    cap,
                )
            }
        }
        x.label(
            a + 24,
            b + 302,
            if id == 9 || id == 10 {
                b"Esc fechar"
            } else {
                b"Enter confirmar       Esc cancelar"
            },
            GREEN,
            cap,
        )
    }
    pub fn event(
        &mut self,
        x: &mut X,
        s: &mut Search,
        e: *const *const i8,
        ev: &[u8],
        key: u32,
    ) -> usize {
        let mut id = self.mode;
        self.mode = 0;
        if id == 13 {
            let a = word(ev, 24);
            let b = word(ev, 26);
            if ev[0] & 127 != 4
                || ev[1] != 1
                || !(self.left..self.left + 280).contains(&a)
                || !(self.top..self.top + 336).contains(&b)
            {
                return 0;
            }
            id = 1 + (b - self.top) / 28;
            if matches!(id, 3 | 9..=12) {
                self.mode = id;
                if id == 10 {
                    self.preview()
                }
                return 0;
            }
        } else if ev[0] & 127 != 2 || key == 0xff1b {
            return 0;
        } else if key != 0xff0d {
            if id == 3 {
                let n = z(&self.field).len();
                if key == 0xff08 && n > 0 {
                    self.field[n - 1] = 0
                } else if (32..127).contains(&key) && n < 2047 {
                    self.field[n] = key as u8;
                    self.field[n + 1] = 0
                }
            }
            self.mode = id;
            return 0;
        }
        let mut st = [0u64; 18];
        if sys(6, p(&self.path), st.as_mut_ptr() as usize, 0) != 0 || st[..2] != self.stat[..2] {
            return 2;
        }
        let path = z(&self.path);
        let cut = path.iter().rposition(|&c| c == 47).unwrap();
        match id {
            1 | 2 => {
                if id == 2 {
                    self.path[cut.max(1)] = 0
                }
                run(e, &[b"/usr/bin/xdg-open\0", &self.path], false);
            }
            3 => {
                if self.field[0] != 47 || sys(21, p(&self.field), 1, 0) != 0 {
                    return 2;
                }
                run(e, &[&self.field, &self.path], false);
            }
            4..=8 => {
                s.clip.begin(match id {
                    4 => 10,
                    5 => 11,
                    _ => 12,
                });
                s.clip.add(
                    b"",
                    match id {
                        6 => &path[cut + 1..],
                        7 => &path[..cut.max(1)],
                        _ => path,
                    },
                );
                s.clip.own(x);
                return 3;
            }
            11 | 12 => {
                let ok = if id == 11 {
                    run(
                        e,
                        &[b"/usr/bin/gio\0", b"trash\0", b"--\0", &self.path],
                        true,
                    )
                } else {
                    sys(
                        if st[3] & 0xf000 == 0x4000 { 84 } else { 87 },
                        p(&self.path),
                        0,
                        0,
                    ) == 0
                };
                return if ok { 1 } else { 2 };
            }
            _ => (),
        }
        0
    }
}
