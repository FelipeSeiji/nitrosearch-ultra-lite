use super::*;
pub const TITLES: [&[u8]; 5] = [b"Arquivo", b"Editar", b"Ver", b"Pesquisar", b"Ajuda"];
pub const LEFT: [usize; 5] = [14, 106, 193, 258, 375];
pub const ITEMS: [&[&[u8]]; 5] = [
    &[
        b"Nova janela             Ctrl+N",
        b"Abrir                    Enter",
        b"Abrir pasta         Ctrl+Enter",
        b"Atualizar \xedndice            F5",
        b"Monitorar altera\xe7\xf5es        F6",
        b"\xcdndice persistente          F7",
        b"Fechar janela           Ctrl+W",
        b"Sair                    Ctrl+Q",
        b"Cancelar atualiza\xe7\xe3o       Esc",
    ],
    &[
        b"Copiar                  Ctrl+C",
        b"Recortar                Ctrl+X",
        b"Copiar caminho    Ctrl+Shift+C",
        b"Selecionar tudo         Ctrl+A",
        b"Desmarcar tudo          Ctrl+D",
        b"Inverter sele\xe7\xe3o        Ctrl+I",
        b"Prefer\xeancias            Ctrl+P",
    ],
    &[
        b"Barra de estado",
        b"Filtros de categoria",
        b"Bot\xe3o de pesquisa",
        b"Arquivos ocultos        Ctrl+H",
        b"Ordem original",
        b"Coluna de extens\xe3o",
        b"Coluna de local",
        b"Coluna de tipo",
        b"Coluna de tamanho",
        b"Coluna de data",
    ],
    &[
        b"Pesquisar no caminho    Ctrl+L",
        b"Diferenciar mai\xfasculas  Ctrl+M",
        b"Express\xe3o regular       Ctrl+R",
        b"Limpar pesquisa            Esc",
    ],
    &[
        b"Guia de pesquisa            F1",
        b"Projeto no GitHub",
        b"Relatar problema",
        b"Sobre o NitroSearch",
    ],
];
pub fn title(x: usize) -> Option<usize> {
    LEFT.iter().rposition(|&l| x >= l && x < 478)
}
pub struct Menu {
    pub open: Option<usize>,
    pub row: usize,
}
impl Menu {
    pub fn toggle(&mut self, i: usize) {
        self.open = if self.open == Some(i) { None } else { Some(i) };
        self.row = 0
    }
    pub fn draw(&self, x: &mut X, width: usize, flags: &[usize], status: &[u8]) {
        x.rect(0, 0, width, 37, BAR);
        for (i, t) in TITLES.iter().enumerate() {
            let on = self.open == Some(i);
            if on {
                x.rect(LEFT[i], 4, t.len() * 9 + 20, 29, GREEN)
            }
            x.label(LEFT[i] + 9, 24, t, if on { BG } else { FG }, 13)
        }
        if width > 666 {
            x.label(width - 218, 24, status, GREEN, 22)
        }
        if let Some(i) = self.open {
            let a = LEFT[i].min(width.saturating_sub(326));
            let h = ITEMS[i].len() * 30 + 10;
            x.rect(a, 36, 322, h, 0x39525a);
            x.rect(a + 1, 37, 320, h - 2, 0x1a2934);
            for (j, item) in ITEMS[i].iter().enumerate() {
                let y = 41 + 30 * j;
                if self.row == j {
                    x.rect(a + 5, y, 312, 29, 0x2b4851)
                }
                if flags.contains(&(10 * i + j)) {
                    x.rect(a + 12, y + 11, 7, 7, GREEN)
                }
                x.label(a + 29, y + 20, item, FG, 32)
            }
        }
    }
    pub fn event(&mut self, ev: &[u8], key: u32, width: usize) -> Option<usize> {
        let typ = ev[0] & 127;
        if typ == 4 && ev[1] == 1 {
            let a = word(ev, 24);
            let b = word(ev, 26);
            if b < 37 {
                if let Some(i) = title(a) {
                    self.toggle(i)
                } else {
                    self.open = None
                }
                return Some(99);
            }
            if let Some(i) = self.open.take() {
                let l = LEFT[i].min(width.saturating_sub(326));
                if (l..l + 322).contains(&a) && b >= 41 && (b - 41) / 30 < ITEMS[i].len() {
                    return Some(i * 10 + (b - 41) / 30);
                }
                return Some(99);
            }
        }
        if typ != 2 {
            return None;
        }
        let state = word(ev, 28);
        if state & 8 != 0 {
            if let Some(i) = b"aevpj".iter().position(|&b| u32::from(b) == key) {
                self.toggle(i);
                return Some(99);
            }
        }
        if let Some(i) = self.open {
            let n = ITEMS[i].len();
            match key {
                0xff52 => self.row = (self.row + n - 1) % n,
                0xff54 => self.row = (self.row + 1) % n,
                0xff51 | 0xff53 => {
                    self.open = Some((i + if key == 0xff51 { 4 } else { 1 }) % 5);
                    self.row = 0
                }
                0xff0d => {
                    self.open = None;
                    return Some(i * 10 + self.row);
                }
                _ => self.open = None,
            }
            return Some(99);
        }
        if state & 4 != 0 {
            return match key {
                110 => Some(0),
                119 | 113 => Some(6),
                99 | 67 if state & 1 != 0 => Some(12),
                99 => Some(10),
                120 => Some(11),
                97 => Some(13),
                100 => Some(14),
                105 => Some(15),
                112 => Some(16),
                108 => Some(30),
                109 => Some(31),
                114 => Some(32),
                _ => None,
            };
        }
        match key {
            0xffbe | 0xffbf => Some(40),
            0xffc3 => Some(4),
            0xffc4 => Some(5),
            _ => None,
        }
    }
}
