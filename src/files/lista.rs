//! A lista de arquivos: so o que esta na tela e desenhado, entao dez arquivos ou cem mil custam o mesmo.
//! Nao conhece janela nenhuma: recebe pontos e teclas e responde o que mudou.
use super::pasta::{Item, Por, data, tamanho, tipo};
use crate::tela::*;
use std::collections::HashSet;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Modo { #[default] Icones, Detalhes, Compacta, Lado, Conteudo }
const LINHA: f32 = 30.0; const CABECA: f32 = 30.0; const FOLGA: f32 = 14.0; const GRUPO: f32 = 38.0;
struct Secao { titulo: String, de: usize, n: usize, y: f32 }
/// O que fazer depois de um clique.
#[derive(Clone, PartialEq, Debug)]
pub enum Diz { Nada, Mudou, Abrir(usize), AoLado(usize), Ordenar(Por), Arrastar, Menu(Option<usize>) }
#[derive(Default)]
struct Aperto { de: (f32, f32), em: Option<usize>, faixa: bool, antes: Vec<bool>, ate: (f32, f32) }
#[derive(Default)]
pub struct Lista {
    pub itens: Vec<Item>, sel: Vec<bool>, secoes: Vec<Secao>, fim: f32, pub foco: Option<usize>, ancora: usize, pub sobre: Option<usize>,
    /// A pasta em que se soltaria o que esta sendo arrastado.
    pub solta: Option<usize>,
    pub modo: Modo, pub icone: f32, pub por: Por, pub desce: bool, pub varios: bool,
    /// Em uma busca, mostra onde cada item esta.
    pub onde: bool, pub computador: bool, pub cortados: HashSet<String>, pub medida: (f32, f32),
    pub rolou: f32, alvo: f32, aperto: Option<Aperto>, digitou: (String, Option<Instant>),
}
impl Lista {
    pub fn nova() -> Lista { Lista { icone: 84.0, varios: true, medida: (800.0, 600.0), ..Default::default() } }

    // ---- Conteudo ----

    /// Com `mantem`, a selecao e a rolagem ficam: e a mesma pasta, atualizada.
    pub fn mostrar(&mut self, itens: Vec<Item>, mantem: bool) {
        let escolhidos: HashSet<String> = if mantem { self.escolhidos().map(|i| i.caminho.clone()).collect() } else { HashSet::new() };
        let foco = if mantem { self.focado().map(|i| i.caminho.clone()) } else { None };
        self.sel = itens.iter().map(|i| escolhidos.contains(&i.caminho)).collect();
        self.foco = foco.and_then(|f| itens.iter().position(|i| i.caminho == f));
        self.itens = itens;
        self.ancora = self.foco.unwrap_or(0);
        (self.sobre, self.solta, self.aperto) = (None, None, None);
        if !mantem { self.rolou = 0.0; }
        self.arrumar();
        self.alvo = self.rolou;
    }
    pub fn escolhidos(&self) -> impl Iterator<Item = &Item> { self.itens.iter().zip(&self.sel).filter(|i| *i.1).map(|i| i.0) }
    pub fn quantos(&self) -> usize { self.sel.iter().filter(|s| **s).count() }
    pub fn escolhido(&self, i: usize) -> bool { self.sel.get(i) == Some(&true) }
    pub fn focado(&self) -> Option<&Item> { self.itens.get(self.foco?) }
    pub fn todos(&mut self, sim: bool) { if self.varios || !sim { self.sel.fill(sim); } }
    pub fn escolher(&mut self, i: usize, mostra: bool) { if i >= self.itens.len() { return; } self.sel.fill(false); self.sel[i] = true; (self.foco, self.ancora) = (Some(i), i); if mostra { self.trazer(i); } }
    pub fn escolher_caminho(&mut self, c: &str) -> bool { let i = self.itens.iter().position(|i| i.caminho.eq_ignore_ascii_case(c)); if let Some(i) = i { self.escolher(i, true); } i.is_some() }
    fn faixa(&mut self, i: usize, soma: bool) { if !soma { self.sel.fill(false); } let a = self.ancora.min(self.itens.len() - 1); self.sel[a.min(i)..=a.max(i)].fill(true); self.foco = Some(i); }

    // ---- Medidas ----

    fn plana(&self) -> bool { self.modo == Modo::Detalhes }
    fn celula(&self) -> (f32, f32) { match self.modo { Modo::Icones => ((self.icone + 30.0).max(if self.computador { 190.0 } else { 104.0 }), self.icone + if self.computador { 74.0 } else { 56.0 }), Modo::Compacta => (220.0, 28.0), Modo::Lado => (250.0, 68.0), Modo::Conteudo => (250.0, 58.0), Modo::Detalhes => (250.0, LINHA) } }
    fn colunas(&self) -> usize { if self.plana() || self.modo == Modo::Conteudo { 1 } else { (((self.medida.0 - FOLGA * 2.0) / self.celula().0) as usize).max(1) } }
    fn passo(&self) -> f32 { (self.medida.0 - FOLGA * 2.0) / self.colunas() as f32 }
    /// Refaz onde cada grupo comeca. Chamar quando a largura, o modo, o tamanho ou os itens mudam.
    pub fn arrumar(&mut self) {
        let (c, h) = (self.colunas(), self.celula().1);
        let mut v: Vec<Secao> = vec![];
        for (i, x) in self.itens.iter().enumerate() { if i > 0 && x.grupo == self.itens[i - 1].grupo { v.last_mut().unwrap().n += 1; } else { v.push(Secao { titulo: x.grupo.1.clone(), de: i, n: 1, y: 0.0 }); } }
        let mut y = if self.plana() { CABECA + 4.0 } else { 8.0 };
        for s in &mut v { if !s.titulo.is_empty() { y += GRUPO; } s.y = y; y += s.n.div_ceil(c) as f32 * h; }
        (self.secoes, self.fim) = (v, y + 12.0);
        self.rolou = self.rolou.clamp(0.0, self.sobra());
        self.alvo = self.alvo.clamp(0.0, self.sobra());
    }
    pub fn sobra(&self) -> f32 { (self.fim - self.medida.1).max(0.0) }
    fn secao_de(&self, i: usize) -> usize { self.secoes.partition_point(|s| s.de <= i).saturating_sub(1) }
    fn secao_em(&self, y: f32) -> usize { self.secoes.partition_point(|s| s.y <= y).saturating_sub(1) }
    fn primeiro(&self, y: f32) -> usize { let Some(s) = self.secoes.get(self.secao_em(y)) else { return 0 }; s.de + (((y - s.y).max(0.0) / self.celula().1) as usize * self.colunas()).min(s.n - 1) }
    pub fn lugar(&self, i: usize) -> Area {
        let s = &self.secoes[self.secao_de(i)];
        let (k, (w, h)) = (i - s.de, self.celula());
        if self.plana() { return area(10.0, s.y + k as f32 * LINHA - self.rolou, (self.medida.0 - 24.0).max(0.0), LINHA); }
        let (c, p) = (self.colunas(), self.passo());
        let (x, y) = (FOLGA + (k % c) as f32 * p, s.y + (k / c) as f32 * h - self.rolou);
        if self.modo == Modo::Icones { area(x + (p - w) / 2.0, y, w, h) } else { area(x + 2.0, y + 1.0, (p - 4.0).max(0.0), h - 2.0) }
    }
    pub fn lugar_do_icone(&self, c: Area) -> Area { if self.modo == Modo::Icones { return area(c.x + (c.w - self.icone) / 2.0, c.y + 6.0, self.icone, self.icone); } let t = match self.modo { Modo::Lado => 48.0, Modo::Conteudo => 40.0, Modo::Compacta => 18.0, _ => 20.0 }; area(c.x + 10.0, c.y + (c.h - t) / 2.0, t, t) }
    /// Onde o nome e editado.
    pub fn lugar_do_nome(&self, i: usize) -> Area {
        let c = self.lugar(i);
        match self.modo {
            Modo::Icones => area(c.x, c.y + self.icone + 12.0, c.w, 26.0),
            Modo::Detalhes => area(c.x + 34.0, c.y + 2.0, self.larguras().0.max(120.0) - 4.0, LINHA - 4.0),
            m => { let x = self.lugar_do_icone(c); let x = x.x + x.w + 6.0; area(x, if m == Modo::Compacta { c.y } else { c.y + 6.0 }, (c.x + c.w - if m == Modo::Conteudo { self.beira() } else { 0.0 } - x - 4.0).max(120.0), 26.0) }
        }
    }
    /// Nome, data, tipo e tamanho. As da direita somem quando falta espaco.
    fn larguras(&self) -> (f32, f32, f32, f32) {
        let w = self.medida.0;
        let tipo = if self.computador { if w > 600.0 { 120.0 } else { 0.0 } } else if w > 760.0 { 170.0 } else { 0.0 };
        let data = if w <= 520.0 { 0.0 } else if self.computador && w > 760.0 { 210.0 } else { 160.0 };
        ((w - 24.0 - 34.0 - 92.0 - tipo - data - 12.0).max(80.0), data, tipo, 92.0)
    }
    fn beira(&self) -> f32 { if self.medida.0 > 480.0 { 210.0 } else { 0.0 } }
    pub fn em(&self, x: f32, y: f32) -> Option<usize> {
        if self.plana() && y < CABECA { return None; }
        let s = self.secoes.get(self.secao_em(y + self.rolou))?;
        let d = y + self.rolou - s.y;
        if d < 0.0 { return None; }
        let (h, c) = (self.celula().1, self.colunas());
        let col = if c == 1 { 0 } else { if x < FOLGA { return None; } ((x - FOLGA) / self.passo()) as usize };
        if col >= c { return None; }
        let k = (d / h) as usize * c + col;
        if k >= s.n { return None; }
        let i = s.de + k;
        let a = self.lugar(i);
        (self.plana() || if self.modo == Modo::Icones { area(a.x + 8.0, a.y + 2.0, a.w - 16.0, a.h - 4.0) } else { a }.tem(x, y)).then_some(i)
    }
    fn cabeca_em(&self, y: f32) -> Option<(usize, usize)> { if self.plana() && y < CABECA { return None; } let y = y + self.rolou; self.secoes.iter().find(|s| !s.titulo.is_empty() && y >= s.y - GRUPO && y < s.y).map(|s| (s.de, s.n)) }

    // ---- Rolagem ----

    pub fn rolar_para(&mut self, y: f32, suave: bool) { self.alvo = y.clamp(0.0, self.sobra()); if !suave { self.rolou = self.alvo; } }
    pub fn roda(&mut self, n: f32) { self.rolar_para(self.alvo - n * if self.modo == Modo::Icones { 132.0 } else { 108.0 }, true); }
    /// Um quadro da rolagem suave. Falso quando chegou.
    pub fn deslizar(&mut self, segundos: f32) -> bool { self.rolou += (self.alvo - self.rolou) * (1.0 - (-segundos.min(0.05) * 22.0).exp()); if (self.alvo - self.rolou).abs() < 0.4 { self.rolou = self.alvo; } self.rolou != self.alvo }
    fn trazer(&mut self, i: usize) {
        let (c, s) = (self.lugar(i), &self.secoes[self.secao_de(i)]);
        // Na primeira linha, o nome do grupo vem junto.
        let cima = c.y + self.rolou - if self.plana() { CABECA } else { 0.0 } - if !s.titulo.is_empty() && i - s.de < self.colunas() { GRUPO } else { 0.0 };
        let baixo = c.y + c.h + self.rolou;
        if cima < self.alvo { self.rolar_para(cima, false); } else if baixo > self.alvo + self.medida.1 { self.rolar_para(baixo - self.medida.1 + 6.0, false); }
    }

    // ---- Mouse ----

    pub fn apertar(&mut self, x: f32, y: f32, dupla: bool, ctrl: bool, shift: bool) -> Diz {
        if self.plana() && y < CABECA { let (n, d, t, _) = self.larguras(); let x = x - 54.0 - n; return Diz::Ordenar(if x < 0.0 { Por::Nome } else if x < d { Por::Data } else if x < d + t { Por::Tipo } else { Por::Tamanho }); }
        let em = self.em(x, y);
        if let Some(i) = em.filter(|_| dupla) { self.aperto = None; return Diz::Abrir(i); }
        let mut antes = vec![false; self.itens.len()];
        match em {
            None => {
                if ctrl || shift { antes = self.sel.clone(); } else { self.sel.fill(false); }
                if let Some((de, n)) = self.cabeca_em(y).filter(|_| self.varios) { self.sel[de..de + n].fill(true); (self.foco, self.ancora) = (Some(de), de); return Diz::Mudou; }
            }
            Some(i) if self.varios && shift => self.faixa(i, ctrl),
            Some(i) if self.varios && ctrl => { self.sel[i] = !self.sel[i]; (self.foco, self.ancora) = (Some(i), i); }
            Some(i) => if !self.sel[i] { self.escolher(i, false); },
        }
        self.aperto = Some(Aperto { de: (x, y + self.rolou), em, faixa: false, antes, ate: (x, y) });
        Diz::Mudou
    }
    pub fn mover(&mut self, x: f32, y: f32) -> Diz {
        let Some(mut a) = self.aperto.take() else { let s = self.em(x, y); return if std::mem::replace(&mut self.sobre, s) != s { Diz::Mudou } else { Diz::Nada } };
        let de = (a.de.0, a.de.1 - self.rolou);
        if !a.faixa && ((x - de.0).abs() > 5.0 || (y - de.1).abs() > 5.0) { if let Some(i) = a.em { return if self.sel[i] { Diz::Arrastar } else { Diz::Nada }; } a.faixa = self.varios; }
        if a.faixa {
            a.ate = (x, y);
            if y < 0.0 { self.rolar_para(self.alvo + y, false); } else if y > self.medida.1 { self.rolar_para(self.alvo + y - self.medida.1, false); }
            let f = retangulo((a.de.0, a.de.1 - self.rolou), a.ate);
            for i in 0..self.itens.len() { let c = self.lugar(i); let c = if self.modo == Modo::Icones { area(c.x + 10.0, c.y + 6.0, c.w - 20.0, c.h - 12.0) } else { c }; self.sel[i] = a.antes[i] || f.cruza(c); }
        }
        let r = if a.faixa { Diz::Mudou } else { Diz::Nada };
        self.aperto = Some(a);
        r
    }
    pub fn soltar(&mut self, ctrl: bool, shift: bool) -> Diz {
        // Um clique sem arrastar em varios escolhidos fica so com aquele.
        if let Some(a) = self.aperto.take() { if let Some(i) = a.em.filter(|_| !a.faixa && !ctrl && !shift && self.quantos() > 1) { self.escolher(i, false); } return Diz::Mudou; }
        Diz::Nada
    }
    pub fn do_meio(&self, x: f32, y: f32) -> Diz { self.em(x, y).map_or(Diz::Nada, Diz::AoLado) }
    pub fn direito(&mut self, x: f32, y: f32) -> Diz { if self.plana() && y < CABECA { return Diz::Nada; } let em = self.em(x, y); match em { Some(i) if !self.sel[i] => self.escolher(i, false), None => self.sel.fill(false), _ => {} } Diz::Menu(em) }
    pub fn sair(&mut self) -> Diz { if self.sobre.take().is_some() { Diz::Mudou } else { Diz::Nada } }

    // ---- Teclado ----

    /// Uma linha acima ou abaixo, passando de um grupo ao outro na mesma coluna.
    fn vizinho(&self, i: usize, desce: bool) -> usize {
        let (n, c) = (self.secao_de(i), self.colunas());
        let (s, k) = (&self.secoes[n], i - self.secoes[n].de);
        let (col, lin) = (k % c, k / c);
        let (s, lin) = if desce { if lin + 1 < s.n.div_ceil(c) { (s, lin + 1) } else { let Some(p) = self.secoes.get(n + 1) else { return i }; (p, 0) } } else if lin > 0 { (s, lin - 1) } else { let Some(p) = n.checked_sub(1).map(|n| &self.secoes[n]) else { return i }; (p, p.n.div_ceil(c) - 1) };
        s.de + (lin * c + col).min(s.n - 1)
    }
    pub fn tecla(&mut self, t: VIRTUAL_KEY, shift: bool) -> bool {
        if self.itens.is_empty() { return false; }
        let (fim, pagina, f) = (self.itens.len() - 1, ((self.medida.1 / self.celula().1) as usize).saturating_sub(1).max(1) * self.colunas(), self.foco);
        let i = match t {
            VK_DOWN => f.map_or(0, |f| self.vizinho(f, true)), VK_UP => f.map_or(0, |f| self.vizinho(f, false)),
            VK_RIGHT if !self.plana() => f.map_or(0, |f| f + 1), VK_LEFT if !self.plana() => f.map_or(0, |f| f.saturating_sub(1)),
            VK_HOME => 0, VK_END => fim, VK_NEXT => f.unwrap_or(0) + pagina, VK_PRIOR => f.unwrap_or(0).saturating_sub(pagina), _ => return false,
        }.min(fim);
        if shift && self.varios { self.faixa(i, false); self.trazer(i); } else { self.escolher(i, true); }
        true
    }
    /// Escrever leva ao nome. A mesma letra de novo passa ao proximo que comeca com ela.
    /// No meio de um nome, o espaco faz parte dele.
    pub fn escrevendo(&self) -> bool { !self.digitou.0.is_empty() && self.digitou.1.is_some_and(|q| q.elapsed().as_millis() <= 900) }
    pub fn letra(&mut self, c: char, agora: Instant) -> bool {
        let novo = self.digitou.1.is_none_or(|q| agora.duration_since(q).as_millis() > 900);
        if c.is_control() || self.itens.is_empty() || c == ' ' && (novo || self.digitou.0.is_empty()) { return false; }
        if novo { self.digitou.0.clear(); }
        self.digitou.0.extend(c.to_lowercase());
        self.digitou.1 = Some(agora);
        let t = &self.digitou.0;
        let uma = t.chars().next().unwrap();
        let mesma = t.chars().all(|c| c == uma);
        let t: String = if mesma { uma.to_string() } else { t.clone() };
        let (de, n) = (self.foco.map_or(0, |f| f + mesma as usize), self.itens.len());
        if let Some(i) = (0..n).map(|k| (de + k) % n).find(|i| self.itens[*i].nome.to_lowercase().starts_with(&t)) { self.escolher(i, true); }
        true
    }

    // ---- Desenho ----

    /// `icone` desenha a figura do item no lugar dado. `viva`: a lista tem o teclado.
    pub fn pintar(&self, d: &Tela, t: &Tema, viva: bool, icone: &mut dyn FnMut(&Tela, &Item, Area)) {
        let (w, h) = self.medida;
        if w < 40.0 || h < 20.0 { return; }
        let topo = if self.plana() { CABECA } else { 0.0 };
        d.cortar(area(0.0, topo, w, h - topo), || {
            for s in &self.secoes[self.secao_em(self.rolou).min(self.secoes.len())..] {
                let y = s.y - GRUPO - self.rolou;
                if y > h { break; }
                if s.titulo.is_empty() { continue; }
                let l = d.medida(&s.titulo, 13.0, true).ceil().min(w - 140.0) + 2.0;
                d.texto(&s.titulo, area(20.0, y + 10.0, l, 22.0), 13.0, true, Lado::Esq, t.texto);
                d.texto(&s.n.to_string(), area(27.0 + l, y + 10.0, 80.0, 22.0), 12.0, false, Lado::Esq, t.fraco);
                if w - 24.0 > 70.0 + l { d.linha(70.0 + l, y + 21.0, w - 94.0 - l, t.borda); }
            }
            for i in self.primeiro(self.rolou + topo)..self.itens.len() { let c = self.lugar(i); if c.y > h { break; } self.um(d, t, viva, i, c, icone); }
            if let Some(a) = self.aperto.as_ref().filter(|a| a.faixa) { let f = retangulo((a.de.0, a.de.1 - self.rolou), a.ate); d.cheio(f, 4.0, Tinta { a: 0.18, ..t.destaque }); d.contorno(f, 4.0, Tinta { a: 0.7, ..t.destaque }, 1.0); }
        });
        if !self.plana() { return; }
        let (n, q, p, _) = self.larguras();
        let titulo = |s: &str, por: Por, x: f32, l: f32| if l > 0.0 { let e = self.por == por; d.texto(&format!("{s}{}", if !e { "" } else if self.desce { "  ↓" } else { "  ↑" }), area(x, 0.0, l - 10.0, CABECA), 11.5, e, Lado::Esq, if e { t.texto } else { t.fraco }); };
        titulo("Nome", Por::Nome, 20.0, n);
        titulo(if self.onde { "Local" } else if self.computador { "Uso" } else { "Modificado" }, Por::Data, 54.0 + n, q);
        if !self.onde { titulo(if self.computador { "Disponível" } else { "Tipo" }, Por::Tipo, 54.0 + n + q, p); }
        titulo("Tamanho", Por::Tamanho, 78.0 + n + q + p, 92.0);
        d.linha(10.0, CABECA - 1.0, w - 24.0, t.borda);
    }
    fn um(&self, d: &Tela, t: &Tema, viva: bool, i: usize, c: Area, icone: &mut dyn FnMut(&Tela, &Item, Area)) {
        let (e, sel) = (&self.itens[i], self.sel[i]);
        let branco = sel && viva;
        let k = if e.oculto() || self.cortados.contains(&e.caminho) { 0.45 } else { 1.0 };
        let tom = |q: Tinta| Tinta { a: q.a * k, ..q };
        let (texto, fraco) = if branco { (tinta(0xFFFFFFFF), tinta(0xFFFFFFFF)) } else { (t.texto, t.fraco) };
        let x = self.lugar_do_icone(c);
        if self.modo == Modo::Icones {
            let f = area(x.x - 6.0, x.y - 4.0, x.w + 12.0, x.h + 8.0);
            if sel || self.solta == Some(i) { d.cheio(f, 10.0, t.aberto); } else if self.sobre == Some(i) { d.cheio(f, 10.0, t.sobre); }
            icone(d, e, x);
            let (l, y) = (c.w - 12.0, x.y + x.h + 8.0);
            let mut v = d.quebrar(e.mostra(), l, 12.5);
            // O que nao coube em duas linhas segue na segunda, que termina em reticencias.
            if v.len() > 2 { let resto = v.split_off(1).join(""); v.push(resto); }
            let a = v.len() as f32 * 17.0;
            if sel { let w = (v.iter().map(|s| d.medida(s, 12.5, false)).fold(0.0, f32::max) + 14.0).min(c.w); d.cheio(area(c.x + (c.w - w) / 2.0, y - 2.0, w, a + 4.0), 6.0, if viva { t.destaque } else { t.aberto }); }
            for (n, s) in v.iter().enumerate() { d.texto(s, area(c.x + 6.0, y + n as f32 * 17.0, l, 17.0), 12.5, false, Lado::Meio, tom(texto)); }
            if e.disco() { uso(d, t, e, area(c.x + 14.0, y + a + 7.0, c.w - 28.0, 5.0), t.destaque); d.texto(&livres(e), area(c.x + 4.0, y + a + 14.0, c.w - 8.0, 18.0), 11.5, false, Lado::Meio, t.fraco); }
            return;
        }
        let fundo = if sel { Some(if viva { t.destaque } else { t.aberto }) } else if self.solta == Some(i) { Some(t.aberto) } else if self.sobre == Some(i) { Some(t.sobre) } else if self.plana() && i % 2 == 1 { Some(Tinta { a: t.sobre.a * 0.4, ..t.sobre }) } else { None };
        if let Some(f) = fundo { d.cheio(c, if self.plana() { 6.0 } else { 8.0 }, f); }
        icone(d, e, x);
        let barra = if branco { tinta(0xFFFFFFFF) } else { t.destaque };
        if self.plana() {
            let (n, q, p, m) = self.larguras();
            let celula = |s: &str, x: f32, l: f32, lado: Lado| if l > 0.0 { d.texto(s, area(x, c.y, l, LINHA), 12.0, false, lado, fraco); };
            d.texto(e.mostra(), area(44.0, c.y, n, LINHA), 12.5, false, Lado::Esq, tom(texto));
            let (xq, xp) = (54.0 + n, 54.0 + n + q);
            if let Some(o) = e.onde.as_ref().filter(|_| self.onde) { celula(o, xq, q + p - 10.0, Lado::Esq); }
            else if e.disco() { if q > 0.0 { uso(d, t, e, area(xq, c.y + LINHA / 2.0 - 3.0, q - 90.0, 6.0), barra); celula(&tamanho(e.tamanho - e.livre.min(e.tamanho)), xq + q - 80.0, 74.0, Lado::Esq); } celula(&tamanho(e.livre), xp, p - 4.0, Lado::Esq); }
            else { celula(&data(e.quando), xq, q - 10.0, Lado::Esq); celula(&o_que_e(e), xp, p - 4.0, Lado::Esq); }
            if !e.pasta || e.disco() { celula(&tamanho(e.tamanho), xp + p, m - 14.0, Lado::Dir); }
            return;
        }
        let conteudo = self.modo == Modo::Conteudo;
        let beira = if conteudo { self.beira() } else { 0.0 };
        let tx = x.x + x.w + 10.0;
        let l = (c.x + c.w - beira - tx - 10.0).max(20.0);
        let y = match self.modo { Modo::Compacta => c.y + (c.h - 20.0) / 2.0, Modo::Conteudo => c.y + 9.0, _ => c.y + 6.0 };
        d.texto(e.mostra(), area(tx, y, l, 20.0), 12.5, false, Lado::Esq, tom(texto));
        if self.modo == Modo::Compacta { return; }
        let miudo = |s: &str, x: f32, y: f32, l: f32| if l > 0.0 { d.texto(s, area(x, y, l, 17.0), 11.5, false, Lado::Esq, fraco); };
        let (bx, bl) = (c.x + c.w - beira, beira - 14.0);
        if e.disco() {
            if beira > 0.0 { uso(d, t, e, area(bx, c.y + 15.0, bl, 5.0), barra); miudo(&livres(e), bx, c.y + 25.0, bl); miudo("Disco", tx, y + 19.0, l); } else { uso(d, t, e, area(tx, y + 24.0, l, 5.0), barra); miudo(&livres(e), tx, y + 33.0, l); }
            return;
        }
        let tam = if e.pasta { String::new() } else { tamanho(e.tamanho) };
        miudo(e.onde.as_deref().filter(|_| self.onde).unwrap_or(&o_que_e(e)), tx, y + 19.0, l);
        if conteudo { miudo(&data(e.quando), bx, y + if tam.is_empty() { 9.0 } else { 1.0 }, bl); miudo(&tam, bx, y + 19.0, bl); } else { miudo(if tam.is_empty() { data(e.quando) } else { tam }.as_str(), tx, y + 35.0, l); }
    }
}
fn retangulo(a: (f32, f32), b: (f32, f32)) -> Area { area(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }
pub fn o_que_e(e: &Item) -> String { if e.disco() { "Disco".into() } else if e.pasta { "Pasta".into() } else { tipo(&e.ext()) } }
pub fn livres(e: &Item) -> String { format!("{} livres de {}", tamanho(e.livre), tamanho(e.tamanho)) }
/// Quanto o disco esta cheio; vermelho quando falta espaco.
pub fn uso(d: &Tela, t: &Tema, e: &Item, a: Area, cor: Tinta) { if e.tamanho == 0 || a.w < 10.0 { return; } let u = e.cheio() as f32; d.cheio(a, a.h / 2.0, t.trilho); d.cheio(area(a.x, a.y, (a.w * u).max(a.h), a.h), a.h / 2.0, if u > 0.9 { tinta(0xFFFF453A) } else { cor }); }

/// Cada visualizacao em uma imagem, com uma pasta inventada.
pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    use super::pasta::{Junta, agora, ordenar};
    let h = agora();
    let mut v: Vec<Item> = ["Clientes", "Projetos", "Fotos da viagem", "Contrato assinado.pdf", "Uma planilha com um nome bem comprido que não cabe.xlsx", "foto 2.jpg", "foto 10.jpg", "Notas.txt", "Vídeo do aniversário.mp4", "Jogo.lnk", ".config", "música.mp3"].iter().enumerate().map(|(n, s)| Item { nome: s.to_string(), caminho: format!("C:\\x\\{s}"), pasta: n < 3, tamanho: if n < 3 { 0 } else { 3u64.pow(n as u32 + 6) }, quando: h - n as u64 * n as u64 * 864_000_000_000, atributos: if s.starts_with('.') { 2 } else { 0 }, onde: Some("C:\\x".into()), ..Default::default() }).collect();
    let discos = vec![Item { nome: "Windows (C:)".into(), caminho: "C:\\".into(), pasta: true, tamanho: 500 << 30, livre: 30 << 30, ..Default::default() }, Item { nome: "Programas (D:)".into(), caminho: "D:\\".into(), pasta: true, tamanho: 2000 << 30, livre: 900 << 30, ..Default::default() }];
    let t = tema(claro);
    for (nome, modo, junta, disco) in [("icones", Modo::Icones, Junta::Nada, false), ("detalhes", Modo::Detalhes, Junta::Data, false), ("compacta", Modo::Compacta, Junta::Nada, false), ("lado", Modo::Lado, Junta::Tipo, false), ("conteudo", Modo::Conteudo, Junta::Nada, false), ("discos", Modo::Icones, Junta::Nada, true), ("discos-detalhes", Modo::Detalhes, Junta::Nada, true)] {
        ordenar(&mut v, Por::Nome, false, junta);
        let mut l = Lista { modo, computador: disco, medida: (820.0, 480.0), ..Lista::nova() };
        l.mostrar(if disco { discos.clone() } else { v.clone() }, false);
        l.escolher(1, false);
        l.sobre = Some(0);
        crate::snap::peca::foto(&format!("{destino}\\lista-{nome}.bmp"), &mut Quadro { l, t }, 820.0, 480.0, k, if claro { 0xFFECECEF } else { 0xFF1E1E20 })?;
    }
    Ok(())
}
struct Quadro { l: Lista, t: Tema }
impl crate::snap::peca::Peca for Quadro { fn pintar(&mut self, d: &Tela, w: f32, h: f32) { d.cheio(area(0.0, 0.0, w, h), 0.0, self.t.fundo); self.l.pintar(d, &self.t, true, &mut |d, e, a| d.colorido(if e.pasta { crate::snap::icones::PASTA } else { crate::snap::icones::FOTO }, a)); } fn evento(&mut self, _: crate::snap::peca::Jan, _: crate::snap::peca::E) -> bool { false } }

#[cfg(test)]
mod testes {
    use super::*;
    const TODOS: [Modo; 5] = [Modo::Icones, Modo::Detalhes, Modo::Compacta, Modo::Lado, Modo::Conteudo];
    fn lista(modo: Modo, n: usize, grupos: usize) -> Lista { let mut l = Lista { modo, medida: (700.0, 500.0), ..Lista::nova() }; l.mostrar((0..n).map(|i| Item { nome: format!("item {i}"), caminho: format!("C:\\item {i}"), grupo: if grupos == 0 { (0, String::new()) } else { ((i * grupos / n) as i32, format!("g{}", i * grupos / n)) }, ..Default::default() }).collect(), false); l }
    fn meio(l: &Lista, i: usize) -> (f32, f32) { let c = l.lugar(i); (c.x + c.w / 2.0, c.y + c.h / 2.0) }
    #[test] fn cada_item_e_achado_no_proprio_centro() { for m in TODOS { for g in [0, 3] { let mut l = lista(m, 200, g); for i in 0..200 { l.trazer(i); let (x, y) = meio(&l, i); assert_eq!(l.em(x, y), Some(i), "{m:?} {g}"); assert!(l.primeiro(l.rolou) <= i); } } } }
    #[test] fn setas_passam_por_todos_os_grupos() { for m in TODOS { let mut l = lista(m, 50, 4); l.tecla(VK_HOME, false); for _ in 0..60 { l.tecla(VK_DOWN, false); } assert!(l.foco.unwrap() >= 50 - l.colunas()); for _ in 0..60 { l.tecla(VK_UP, false); } assert_eq!(l.foco, Some(0), "{m:?}"); l.tecla(VK_END, true); assert_eq!(l.quantos(), 50); } }
    #[test] fn cliques_e_faixa() {
        let mut l = lista(Modo::Detalhes, 20, 0);
        let p = |l: &Lista, i| meio(l, i);
        let (x, y) = p(&l, 2); l.apertar(x, y, false, false, false); l.soltar(false, false);
        let (x, y) = p(&l, 5); l.apertar(x, y, false, false, true); l.soltar(false, true);
        assert_eq!(l.quantos(), 4);
        let (x, y) = p(&l, 3); l.apertar(x, y, false, true, false); l.soltar(true, false);
        assert_eq!((l.quantos(), l.escolhido(3)), (3, false));
        // Arrastar um dos escolhidos leva todos; clicar nele deixa so ele.
        let (x, y) = p(&l, 4); l.apertar(x, y, false, false, false);
        assert_eq!((l.mover(x + 9.0, y), l.quantos()), (Diz::Arrastar, 3));
        l.apertar(x, y, false, false, false); l.soltar(false, false);
        assert_eq!(l.quantos(), 1);
        assert_eq!(l.apertar(x, y, true, false, false), Diz::Abrir(4));
        assert_eq!(l.apertar(30.0, 10.0, false, false, false), Diz::Ordenar(Por::Nome));
        let mut l = lista(Modo::Icones, 3, 0);
        l.apertar(690.0, 400.0, false, false, false);
        assert_eq!(l.mover(5.0, 5.0), Diz::Mudou);
        assert_eq!(l.quantos(), 3);
    }
    #[test] fn atualizar_mantem_a_escolha_e_escrever_acha() {
        let mut l = lista(Modo::Icones, 30, 0);
        l.escolher(7, true);
        let v = l.itens.iter().rev().cloned().collect();
        l.mostrar(v, true);
        assert_eq!((l.foco, l.quantos()), (Some(22), 1));
        let t = Instant::now();
        for c in "item 12".chars() { l.letra(c, t); }
        assert_eq!(l.focado().unwrap().nome, "item 12");
        assert!(!lista(Modo::Icones, 3, 0).letra(' ', t));
        let mut vazia = lista(Modo::Lado, 0, 0);
        assert!(!vazia.tecla(VK_DOWN, false) && vazia.em(50.0, 50.0).is_none());
        assert_eq!(vazia.apertar(50.0, 50.0, false, false, false), Diz::Mudou);
    }
}
