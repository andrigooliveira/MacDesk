//! Mission Control: todas as janelas abertas lado a lado, ao vivo, cada uma no seu monitor. Clique ou Enter escolhe; Esc ou o fundo volta.
//! Sao duas janelas por monitor: atras, a area de trabalho escurecida e as miniaturas, que o proprio Windows desenha por cima de tudo
//! o que houver ali; na frente, os nomes, o contorno e o mouse.
use crate::idioma::tr;
use super::icones::{self, Icone};
use super::{CASA, ajustes, previas, programas};
use crate::files::alheias::{self, classe, h};
use crate::snap::peca::{self, E, Jan, Modo, Molde, Peca};
use crate::snap::tomada::{Monitor, alt, cruzar, larg, monitores, mouse, tem};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const VAO: f32 = 44.0; const NOME: f32 = 40.0; const BEIRA: f32 = 60.0; const ANEL: f32 = 5.0; const VOO: f32 = 0.26;
struct Cartao { n: isize, espelho: Option<isize>, /** Em pontos da tela: onde ela esta de verdade e o lugar dela aqui. */ de: Area, para: Area, mini: bool, titulo: String, chave: String }
struct Palco { mon: Monitor, fundo: Jan, v: Vec<Cartao>, escolhido: Option<usize>, fecha: bool, vai: bool, desde: Instant, voa: bool, acende: Option<Instant>, frente: isize, /** Os botoes de fechar, como foram desenhados. */ botoes: Vec<Area> }
thread_local! {
    static PALCOS: RefCell<Vec<Jan>> = const { RefCell::new(vec![]) };
    static SAINDO: Cell<bool> = const { Cell::new(false) };
    static ESCOLHIDA: Cell<isize> = const { Cell::new(0) };
    static ICONES: RefCell<HashMap<String, Arc<Icone>>> = RefCell::default();
}
const QUADRO: usize = 1; const VOLTA: usize = 2; const PRIMEIRO: usize = 3; const ULTIMO: usize = 4; const CONFERE: usize = 5; const ACENDE: usize = 6;
pub fn aberto() -> bool { PALCOS.with_borrow(|p| !p.is_empty()) }
pub fn alternar() { if aberto() { fechar(0); } else { abrir(); } }
/// As janelas voam de volta para o lugar; a escolhida ja vem para a frente.
pub fn fechar(escolhida: isize) {
    if !aberto() || SAINDO.replace(true) { return; }
    ESCOLHIDA.set(escolhida);
    if escolhida != 0 { programas::trazer(escolhida); }
    for j in PALCOS.with_borrow(|p| p.clone()) { j.avisar(VOLTA); }
}
fn pousou(j: Jan) { PALCOS.with_borrow_mut(|p| p.retain(|x| *x != j)); if !aberto() { SAINDO.set(false); ICONES.with_borrow_mut(|v| v.clear()); } }

fn abrir() {
    super::iniciar::fechar(); super::painel::fechar(); previas::fechar();
    let janelas = programas::abertas();
    let mons = monitores();
    let c = mouse();
    let mut chaves: Vec<String> = vec![];
    let mut foco = None;
    let dona = |n: isize| { use windows::Win32::Graphics::Gdi::*; let m = unsafe { MonitorFromWindow(h(n), MONITOR_DEFAULTTONEAREST).0 as isize }; mons.iter().position(|x| x.h == m).unwrap_or(0) };
    for (i, m) in mons.iter().enumerate() {
        let molde = |titulo: &str, modo, foco| Molde { titulo: titulo.into(), onde: m.area, k: m.k, leve: modo == Modo::Placa, modo, foco, oculta: false, casa: CASA, ..Default::default() };
        let Ok(fundo) = peca::abrir(molde("MacBar Missão Fundo", Modo::Placa, false), Fundo) else { continue };
        area_de_trabalho(fundo, m);
        let mut p = Palco { mon: *m, fundo, v: vec![], escolhido: None, fecha: false, vai: true, desde: Instant::now(), voa: true, acende: None, frente: 0, botoes: vec![] };
        p.montar(janelas.iter().copied().filter(|n| dona(*n) == i).collect());
        p.por(0.0);
        chaves.extend(p.v.iter().map(|c| c.chave.clone()));
        fundo.mostrar(false);
        let Ok(j) = peca::abrir(molde("Mission Control", Modo::Camada, true), p) else { fundo.fechar(); continue };
        // Durante o voo so se veem as janelas.
        j.forca(0.0);
        j.tempo(QUADRO, 10); j.tempo(CONFERE, 300);
        PALCOS.with_borrow_mut(|v| v.push(j));
        if foco.is_none() || tem(m.area, c.x, c.y) { foco = Some(j); }
    }
    for j in PALCOS.with_borrow(|p| p.clone()) { if Some(j) != foco { j.mostrar(false); } }
    // Quem recebe o teclado e a tela onde esta o mouse.
    if let Some(j) = foco { peca::adiar(move || j.mostrar(true)); }
    vestir(chaves);
}
fn vestir(mut v: Vec<String>) {
    v.sort(); v.dedup(); v.retain(|c| !c.is_empty() && !ICONES.with_borrow(|i| i.contains_key(c)));
    crate::casco::em_outra_linha(move || for c in v { if let Some(i) = icones::ler(&c, &programas::nome(&c), 96) { super::entregar(Box::new(move || if aberto() { ICONES.with_borrow_mut(|v| v.insert(c, i)); for j in PALCOS.with_borrow(|p| p.clone()) { j.redesenhar(); } })); } });
}
/// O papel de parede e os icones, escurecidos.
fn area_de_trabalho(em: Jan, m: &Monitor) {
    let mut v: Vec<isize> = alheias::de_cima().into_iter().filter(|n| ["Progman", "WorkerW", "MacDesk.Area"].contains(&classe(*n).as_str()) && unsafe { IsWindowVisible(h(*n)).as_bool() }).collect();
    // A nossa area tapa a do Windows: como as duas ficam meio transparentes, os icones de baixo apareceriam junto.
    let tapa = |n: isize| { let mut r = RECT::default(); classe(n) == "MacDesk.Area" && unsafe { GetWindowRect(h(n), &mut r) }.is_ok() && cruzar(r, m.area) == m.area };
    if let Some(i) = v.iter().position(|n| tapa(*n)) { v.truncate(i + 1); }
    v.reverse();
    for n in v {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(h(n), &mut r) }.is_err() { continue; }
        let a = cruzar(r, m.area);
        if larg(a) <= 0 || alt(a) <= 0 { continue; }
        let Some((e, ..)) = previas::espelhar(em, n) else { continue };
        let anda = |q: RECT, x: i32, y: i32| RECT { left: q.left - x, top: q.top - y, right: q.right - x, bottom: q.bottom - y };
        previas::situar(e, anda(a, m.area.left, m.area.top), Some(anda(a, r.left, r.top)), 105);
    }
}
struct Fundo;
impl Peca for Fundo { fn pintar(&mut self, d: &Tela, w: f32, h: f32) { d.cheio(area(0.0, 0.0, w, h), 0.0, tinta(0xFF000000)); } }

// ---- O arranjo ----

/// Reparte as janelas em fileiras, todas com a mesma reducao: a maior continua a maior. `ponto`: a escala do monitor.
fn arranjar(janelas: &[Area], sala: Area, vao: f32, nome: f32, ponto: f32) -> Vec<Area> {
    // Uma janelinha nao pode virar um pontinho.
    let tam: Vec<(f32, f32)> = janelas.iter().map(|j| { let f = (420.0 * ponto / j.w.max(j.h).max(1.0)).max(1.0); ((j.w * f).max(1.0), (j.h * f).max(1.0)) }).collect();
    let mut ordem: Vec<usize> = (0..janelas.len()).collect();
    ordem.sort_by(|a, b| (janelas[*a].y + janelas[*a].h / 2.0).total_cmp(&(janelas[*b].y + janelas[*b].h / 2.0)));
    let alto = |f: &[usize]| f.iter().map(|i| tam[*i].1).fold(0.0, f32::max);
    let larga = |f: &[usize]| f.iter().map(|i| tam[*i].0).sum::<f32>();
    let mut melhor: (f32, Vec<Vec<usize>>) = (0.0, vec![]);
    for n in 1..=janelas.len() {
        let f = fileiras(&ordem, &tam, n);
        let cabe = f.iter().map(|f| (sala.w - vao * (f.len() - 1) as f32) / larga(f)).fold(f32::MAX, f32::min);
        let desce = (sala.h - vao * (f.len() - 1) as f32 - nome * f.len() as f32) / f.iter().map(|f| alto(f)).sum::<f32>();
        let e = cabe.min(desce).min(0.82);
        // No empate, menos fileiras.
        if e > melhor.0 * 1.02 { melhor = (e, f); }
    }
    let (e, f) = melhor;
    let mut r = vec![area(sala.x, sala.y, 1.0, 1.0); janelas.len()];
    let total = f.iter().map(|f| alto(f) * e + nome).sum::<f32>() + vao * f.len().saturating_sub(1) as f32;
    let mut y = sala.y + (sala.h - total) / 2.0;
    for mut f in f {
        let h = alto(&f) * e;
        let mut x = sala.x + (sala.w - larga(&f) * e - vao * (f.len() - 1) as f32) / 2.0;
        f.sort_by(|a, b| (janelas[*a].x + janelas[*a].w / 2.0).total_cmp(&(janelas[*b].x + janelas[*b].w / 2.0)));
        // Os nomes da fileira ficam na mesma linha.
        for i in f { let (w, a) = (tam[i].0 * e, tam[i].1 * e); r[i] = area(x, y + h - a, w, a); x += w + vao; }
        y += h + nome + vao;
    }
    r
}
/// De larguras parecidas, sem deixar nenhuma vazia.
fn fileiras(ordem: &[usize], tam: &[(f32, f32)], n: usize) -> Vec<Vec<usize>> {
    let alvo = ordem.iter().map(|i| tam[*i].0).sum::<f32>() / n as f32;
    let (mut r, mut usado) = (vec![vec![]], 0.0);
    for (q, i) in ordem.iter().enumerate() {
        let (l, restam, faltam) = (tam[*i].0, ordem.len() - q, n - r.len());
        if !r.last().unwrap().is_empty() && faltam > 0 && (restam <= faltam || usado + l / 2.0 > alvo * r.len() as f32) { r.push(vec![]); }
        r.last_mut().unwrap().push(*i);
        usado += l;
    }
    r
}
/// A mais proxima naquela direcao.
fn vizinha(v: &[Area], de: usize, x: f32, y: f32) -> Option<usize> {
    let c = |a: &Area| (a.x + a.w / 2.0, a.y + a.h / 2.0);
    let o = c(&v[de]);
    (0..v.len()).filter(|i| *i != de).filter_map(|i| { let q = c(&v[i]); let (dx, dy) = (q.0 - o.0, q.1 - o.1); let (frente, lado) = (dx * x + dy * y, (dx * y).abs() + (dy * x).abs()); (frente > 1.0 && lado < frente * 2.5).then_some((i, frente + 2.0 * lado)) }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
}

impl Palco {
    fn montar(&mut self, janelas: Vec<isize>) {
        for c in self.v.drain(..) { if let Some(e) = c.espelho { previas::soltar(e); } }
        let (m, k) = (self.mon.area, self.mon.k);
        let sala = area(m.left as f32 + BEIRA * k, m.top as f32 + BEIRA * k, (larg(m) as f32 - 2.0 * BEIRA * k).max(1.0), (alt(m) as f32 - 2.0 * BEIRA * k).max(1.0));
        let v: Vec<(isize, Option<isize>, Area, bool)> = janelas.into_iter().map(|n| {
            let (q, mini) = (programas::quadro(n), programas::minimizada(n));
            let e = previas::espelhar(self.fundo, n);
            let (w, a) = match e { Some((_, w, a)) => (w, a), None if mini => (800, 500), None => (larg(q).max(1), alt(q).max(1)) };
            let (w, a) = (w as f32, a as f32);
            (n, e.map(|e| e.0), if mini { area(sala.x + sala.w / 2.0, sala.y + sala.h / 2.0, w, a) } else { area(q.left as f32, q.top as f32, w, a) }, mini)
        }).collect();
        let lugares = arranjar(&v.iter().map(|x| x.2).collect::<Vec<_>>(), sala, VAO * k, NOME * k, k);
        self.v = v.into_iter().zip(lugares).map(|((n, espelho, de, mini), para)| {
            let q = programas::quadro(n);
            let de = if mini { para.folga(-para.w * 0.08) } else { area(de.x, de.y, larg(q).max(1) as f32, alt(q).max(1) as f32) };
            Cartao { n, espelho, de, para, mini, titulo: programas::titulo(n), chave: programas::chave_guardada(n) }
        }).collect();
        self.escolhido = None;
    }
    /// O Windows move as miniaturas: aqui so se diz onde cada uma esta. 0: onde a janela esta de verdade; 1: no lugar dela aqui.
    fn por(&self, t: f32) {
        for c in &self.v {
            let Some(e) = c.espelho else { continue };
            let f = |a: f32, b: f32| a + (b - a) * t;
            let (x, y) = (f(c.de.x, c.para.x) - self.mon.area.left as f32, f(c.de.y, c.para.y) - self.mon.area.top as f32);
            let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + f(c.de.w, c.para.w)).round() as i32, bottom: (y + f(c.de.h, c.para.h)).round() as i32 };
            previas::situar(e, r, None, if c.mini && c.n != self.frente { (255.0 * t) as u8 } else { 255 });
        }
    }
    fn quadro(&mut self, j: Jan) {
        let x = (self.desde.elapsed().as_secs_f32() / VOO).min(1.0);
        let t = 1.0 - (1.0 - x).powi(3);
        self.por(if self.vai { t } else { 1.0 - t });
        if x < 1.0 { return; }
        j.parar(QUADRO); self.voa = false;
        if self.vai { self.acende = Some(Instant::now()); j.tempo(ACENDE, 10); } else { peca::adiar(move || { pousou(j); j.fechar(); }); }
    }
    fn voltar(&mut self, j: Jan) {
        j.parar(CONFERE); j.parar(ACENDE);
        self.vai = false; self.frente = ESCOLHIDA.get();
        // A escolhida pousa por cima das outras: a miniatura aberta por ultimo e a da frente.
        if let Some(c) = self.v.iter_mut().find(|c| c.n == self.frente && !c.mini && c.espelho.is_some()) { if let Some((e, ..)) = previas::espelhar(self.fundo, c.n) { if let Some(a) = c.espelho.replace(e) { previas::soltar(a); } } }
        self.por(1.0);
        j.forca(0.0);
        self.desde = Instant::now(); self.voa = true; j.tempo(QUADRO, 10);
    }
    /// Uma janela abriu, fechou ou mudou de nome com a tela aberta.
    fn conferir(&mut self, j: Jan) {
        if self.voa { return; }
        let v: Vec<isize> = self.v.iter().map(|c| c.n).filter(|n| programas::e_programa(*n)).collect();
        if v.len() != self.v.len() { self.montar(v); self.por(1.0); j.redesenhar(); }
    }
    /// Na medida do desenho.
    fn aqui(&self, a: Area) -> Area { let (m, k) = (self.mon.area, self.mon.k); area((a.x - m.left as f32) / k, (a.y - m.top as f32) / k, a.w / k, a.h / k) }
    /// A faixa do nome, embaixo da janela, e o botao de fechar, na ponta dela.
    fn nome(&self, i: usize, d: &Tela) -> (Area, Area, f32) {
        let a = self.aqui(self.v[i].para);
        let l = (d.medida(&self.v[i].titulo, 13.0, true).ceil() + 1.0).min(300.0).min((a.w.max(150.0) - 83.0).max(40.0));
        // Do outro lado fica um espaco igual ao do botao, para o nome continuar no meio.
        let t = area(a.x + a.w / 2.0 - (l + 83.0) / 2.0, a.y + a.h + 9.0, l + 83.0, 24.0);
        (t, area(t.x + t.w - 22.0, t.y + 1.0, 22.0, 22.0), l)
    }
    fn em(&self, x: f32, y: f32) -> Option<usize> { (0..self.v.len()).rev().find(|i| { let a = self.aqui(self.v[*i].para); a.folga(ANEL).tem(x, y) || area(a.x + a.w / 2.0 - a.w.max(150.0) / 2.0, a.y + a.h, a.w.max(150.0), 34.0).tem(x, y) }) }
    /// As setas passam de um monitor para o outro.
    fn passar(&self, j: Jan, para: f32) {
        let v = PALCOS.with_borrow(|p| p.clone());
        let Some(i) = v.iter().position(|x| *x == j).filter(|_| v.len() > 1) else { return };
        let n = v[(i as i32 + if para > 0.0 { 1 } else { -1 }).rem_euclid(v.len() as i32) as usize];
        peca::adiar(move || { n.mostrar(true); n.avisar(if para > 0.0 { PRIMEIRO } else { ULTIMO }); });
    }
    fn andar(&mut self, j: Jan, x: f32, y: f32) {
        if self.v.is_empty() { return self.passar(j, x + y); }
        let Some(e) = self.escolhido else { self.escolhido = Some(0); return };
        let v: Vec<Area> = self.v.iter().map(|c| c.para).collect();
        match vizinha(&v, e, x, y) { Some(i) => self.escolhido = Some(i), None => if x != 0.0 { self.escolhido = None; self.passar(j, x); } }
    }
}
impl Peca for Palco {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        // Quase nada, mas o bastante para o clique nao atravessar.
        d.cheio(area(0.0, 0.0, w, h), 0.0, tinta(0x01000000));
        let branco = tinta(0xFFFFFFFF);
        if self.v.is_empty() { d.texto(tr("Nenhuma janela aberta"), area(0.0, 0.0, w, h), 17.0, false, Lado::Meio, tinta(0xCCFFFFFF)); }
        let mut botoes = vec![];
        for (i, c) in self.v.iter().enumerate() {
            let (a, sim) = (self.aqui(c.para), self.escolhido == Some(i));
            let icone = ICONES.with_borrow(|v| v.get(&c.chave).cloned());
            if c.espelho.is_none() { d.cheio(a, 8.0, tinta(0x50FFFFFF)); if let Some(q) = &icone { icones::por(d, q, area(a.x + a.w / 2.0 - 36.0, a.y + a.h / 2.0 - 36.0, 72.0, 72.0), 1.0); } }
            if sim { d.contorno(a.folga(ANEL - 1.5), 8.0, ajustes::tema().destaque, 3.0); }
            let (t, x, l) = self.nome(i, d);
            botoes.push(x);
            if let Some(q) = &icone { icones::por(d, q, area(t.x + 28.0, t.y + 2.0, 20.0, 20.0), 1.0); }
            d.texto(&c.titulo, area(t.x + 55.0, t.y, l, t.h), 13.0, true, Lado::Esq, branco);
            if sim { if self.fecha { d.bola(x.x + 11.0, x.y + 11.0, 11.0, tinta(0x50FFFFFF)); } d.simbolo("\u{E8BB}", x, 8.5, branco); }
        }
        self.botoes = botoes;
    }
    fn cursor(&self) -> windows::core::PCWSTR { if self.escolhido.is_some() { IDC_HAND } else { IDC_ARROW } }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(QUADRO) => self.quadro(j),
            E::Tempo(ACENDE) => { let f = self.acende.map_or(1.0, |q| q.elapsed().as_secs_f32() / 0.11); j.forca(f); if f >= 1.0 { j.parar(ACENDE); } }
            E::Tempo(CONFERE) => self.conferir(j),
            E::Tempo(VOLTA) => self.voltar(j),
            E::Tempo(PRIMEIRO) => { self.escolhido = (!self.v.is_empty()).then_some(0); j.redesenhar(); }
            E::Tempo(ULTIMO) => { self.escolhido = self.v.len().checked_sub(1); j.redesenhar(); }
            _ if SAINDO.get() && !matches!(e, E::Cru(..)) => {}
            E::Move(x, y) => { let i = self.em(x, y); let f = i.and_then(|i| self.botoes.get(i)).is_some_and(|b| b.tem(x, y)); if i != self.escolhido && i.is_some() || f != self.fecha { if i.is_some() { self.escolhido = i; } self.fecha = f; j.redesenhar(); } }
            E::Sobe(x, y) => match self.em(x, y) { Some(i) if self.fecha => programas::encerrar(self.v[i].n), Some(i) => { let n = self.v[i].n; peca::adiar(move || fechar(n)); } None => peca::adiar(|| fechar(0)) },
            E::Meio(x, y) => if let Some(i) = self.em(x, y) { programas::encerrar(self.v[i].n); },
            E::Tecla(k) => {
                match k {
                    VK_ESCAPE => peca::adiar(|| fechar(0)),
                    VK_RETURN | VK_SPACE => if let Some(i) = self.escolhido { let n = self.v[i].n; peca::adiar(move || fechar(n)); },
                    VK_LEFT => self.andar(j, -1.0, 0.0), VK_RIGHT => self.andar(j, 1.0, 0.0), VK_UP => self.andar(j, 0.0, -1.0), VK_DOWN => self.andar(j, 0.0, 1.0),
                    VK_TAB => if let n @ 1.. = self.v.len() { self.escolhido = Some(match self.escolhido { None => if peca::teclas().1 { n - 1 } else { 0 }, Some(i) => (i + if peca::teclas().1 { n - 1 } else { 1 }) % n }); },
                    _ => return false,
                }
                j.redesenhar();
            }
            // O foco foi para um programa de fora, e nao para a nossa tela do outro monitor.
            E::Foco(false) => peca::adiar(|| { let f = Jan(unsafe { GetForegroundWindow().0 as isize }); if !SAINDO.get() && !PALCOS.with_borrow(|p| p.contains(&f)) { fechar(0); } }),
            E::Cru(WM_DESTROY, ..) => { for c in self.v.drain(..) { if let Some(e) = c.espelho { previas::soltar(e); } } self.fundo.fechar(); peca::adiar(move || pousou(j)); }
            _ => return false,
        }
        true
    }
}

/// Sem as miniaturas, que so o Windows desenha: no lugar delas fica o icone.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let r = RECT { left: 0, top: 0, right: 1600, bottom: 900 };
    let exp = programas::explorer();
    if let Some(i) = icones::ler(&exp, "MacFiles", 96) { ICONES.with_borrow_mut(|v| v.insert(exp.clone(), i)); }
    let janelas = [area(100.0, 60.0, 900.0, 600.0), area(700.0, 200.0, 800.0, 640.0), area(40.0, 500.0, 420.0, 300.0), area(300.0, 100.0, 1200.0, 700.0)];
    let l = arranjar(&janelas, area(BEIRA, BEIRA, 1480.0, 780.0), VAO, NOME, 1.0);
    let mut p = Palco { mon: Monitor { h: 0, area: r, livre: r, k: 1.0 }, fundo: Jan(0), v: l.into_iter().enumerate().map(|(i, para)| Cartao { n: i as isize, espelho: None, de: para, para, mini: false, titulo: ["Documentos", "Uma janela de nome comprido que não cabe embaixo dela de jeito nenhum", "Conversa", "Projeto"][i].into(), chave: exp.clone() }).collect(), escolhido: Some(1), fecha: true, vai: true, desde: Instant::now(), voa: false, acende: None, frente: 0, botoes: vec![] };
    let fundo = if tom == "claro" { 0xFF5A6A7A } else { 0xFF10202E };
    peca::foto(&format!("{destino}\\missao-{tom}.bmp"), &mut p, 1600.0, 900.0, k, fundo)?;
    ICONES.with_borrow_mut(|v| v.clear());
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    const SALA: Area = Area { x: 60.0, y: 60.0, w: 1800.0, h: 960.0 };
    #[test] fn cabem_sem_se_cobrir() {
        for n in 1..=24usize {
            let v: Vec<Area> = (0..n).map(|i| area((i * 37 % 900) as f32, (i * 53 % 500) as f32, 300.0 + (i * 211 % 1500) as f32, 200.0 + (i * 97 % 800) as f32)).collect();
            let r = arranjar(&v, SALA, 44.0, 40.0, 1.0);
            assert_eq!(r.len(), n);
            for (i, a) in r.iter().enumerate() {
                assert!(a.x >= SALA.x - 0.5 && a.x + a.w <= SALA.x + SALA.w + 0.5 && a.y >= SALA.y - 0.5 && a.y + a.h + 40.0 <= SALA.y + SALA.h + 0.5, "{n} {i} {a:?}");
                assert!((a.w / a.h - v[i].w / v[i].h).abs() < 0.01);
                assert!(r[..i].iter().all(|b| !b.cruza(*a)), "{n} {i}");
            }
        }
        assert!(arranjar(&[], SALA, 44.0, 40.0, 1.0).is_empty());
        // Uma so nao passa de 82% do tamanho real.
        assert!((arranjar(&[area(0.0, 0.0, 1000.0, 600.0)], SALA, 44.0, 40.0, 1.0)[0].w - 820.0).abs() < 0.1);
    }
    #[test] fn anda_pelas_setas() {
        let v = [area(0.0, 0.0, 100.0, 100.0), area(200.0, 0.0, 100.0, 100.0), area(100.0, 200.0, 100.0, 100.0)];
        assert_eq!([vizinha(&v, 0, 1.0, 0.0), vizinha(&v, 0, 0.0, 1.0), vizinha(&v, 2, 0.0, -1.0), vizinha(&v, 1, 1.0, 0.0), vizinha(&v, 0, -1.0, 0.0)], [Some(1), Some(2), Some(0), None, None]);
    }
}
