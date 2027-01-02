//! A dock: os programas fixados e os abertos, com o aumento sob o mouse e o icone que segue a mao ao trocar de lugar.
//! As medidas valem para icones de 50 pontos; a dock inteira acompanha o tamanho deles.
use crate::idioma::tr;
use super::ajustes::{self, Fixo};
use super::icones::{self, Icone};
use super::programas::{self, INICIAR, LIXEIRA};
use super::{CASA, avisos, desenhos, genio, pilha, previas, topo, vidro};
use crate::files::alheias;
use crate::json::J;
use crate::menu::{Item, item, limpar, risco};
use crate::janela::Fazer;
use crate::snap::peca::{self, E, Jan, Molde, Peca, menu};
use crate::snap::tomada::{Monitor, monitores, mouse, tem};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::{ABE_BOTTOM, ABM_NEW, ABM_REMOVE, ABM_SETPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const RISCO: f32 = 13.0; const LADO: f32 = 12.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Onde { Esq, Meio, Dir }
/// Os ajustes que o desenho consulta a todo instante, lidos uma vez.
#[derive(Clone, Copy, Debug)]
pub struct Medidas { pub tam: f32, amplia: f32, espaco: f32, grossura: f32, pontas: f32, folga: f32, raio: f32, alcance: f32, onde: Onde, risco: bool, marca: Marca, apaga: bool, placa: bool, pontos: Marcas }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Marca { Ponto, Traco }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Marcas { Nenhuma, Uma, PorJanela }
impl Medidas {
    pub fn ler() -> Medidas {
        let n = ajustes::num; let g = n("Thickness"); let i = ajustes::txt("Indicator");
        Medidas { tam: n("IconSize") / 50.0, amplia: n("Magnification"), espaco: n("Spacing"), grossura: g, pontas: n("EndSpace"), folga: n("EdgeGap"), raio: n("CornerRadius").min(g / 2.0), alcance: n("Reach"),
            onde: match ajustes::txt("Alignment").as_str() { "Left" => Onde::Esq, "Right" => Onde::Dir, _ => Onde::Meio }, risco: ajustes::sim("ShowDivider"), marca: if i == "Line" { Marca::Traco } else { Marca::Ponto },
            apaga: ajustes::sim("DimClosed"), placa: ajustes::sim("IconPlate"), pontos: match i.as_str() { "None" => Marcas::Nenhuma, "PerWindow" => Marcas::PorJanela, _ => Marcas::Uma } }
    }
    fn passo(&self) -> f32 { 50.0 + self.espaco }
    /// Do fim da prateleira ate o comeco dos icones: a borda e a ponta livre.
    fn dentro(&self) -> f32 { 1.0 + self.pontas }
    fn pe(&self) -> f32 { (self.grossura - 52.0) / 2.0 + 2.0 }
    /// Quanto o maior icone passa do topo da prateleira.
    fn sobra(&self) -> f32 { (50.0 * (1.0 + self.amplia) - (self.grossura - 2.0 - self.pe())).max(0.0) * self.tam }
    pub fn altura(&self) -> f32 { (self.grossura + 50.0 * self.amplia + 60.0) * self.tam + self.folga }
    fn escondida(&self) -> f32 { self.grossura * self.tam + self.folga + 4.0 }
}

// ---- O que ha nela ----

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Grupo { Comeco, Fixo, Aberto, Ponta }
pub struct Celula { pub chave: String, pub nome: String, pub grupo: Grupo, pub pasta: bool, pub janelas: Vec<isize>, pub icone: Option<Arc<Icone>>, novas: u32, /** Da Lixeira. */ cheia: Option<bool>, zoom: f32, dx: f32, dy: f32, erguida: f32, pulando: Option<Instant> }
impl Celula {
    pub fn nova(chave: &str, nome: &str, grupo: Grupo) -> Celula { Celula { chave: chave.into(), nome: nome.into(), grupo, pasta: false, janelas: vec![], icone: None, novas: 0, cheia: None, zoom: 1.0, dx: 0.0, dy: 0.0, erguida: 0.0, pulando: None } }
    /// Iniciar, Lixeira e pastas: nao tem janelas nem saem do lugar.
    fn especial(&self) -> bool { matches!(self.grupo, Grupo::Comeco | Grupo::Ponta) }
    fn larg(&self, m: &Medidas) -> f32 { m.passo() * self.zoom }
}
/// As celulas em ordem, sempre com os grupos juntos.
pub struct Fila { pub v: Vec<Celula>, pub m: Medidas, pub desliza: f32 }
impl Fila {
    /// Onde ha um risco: antes desta celula.
    fn risca(&self, i: usize) -> bool { self.m.risco && i > 0 && { let (a, b) = (self.v[i - 1].grupo, self.v[i].grupo); a != b && b >= Grupo::Aberto } }
    fn riscos(&self) -> f32 { (0..self.v.len()).filter(|i| self.risca(*i)).count() as f32 * RISCO }
    fn base(&self) -> f32 { self.v.len() as f32 * self.m.passo() + self.riscos() }
    fn total(&self) -> f32 { self.v.iter().map(|c| c.larg(&self.m)).sum::<f32>() + self.riscos() }
    /// Quanto a dock cresce com o mouse em um ponto dela, quanto disso fica a esquerda dele, e o aumento de cada um.
    fn onda(&self, mouse: f32, forca: f32) -> (f32, f32, Vec<f32>) {
        let (mut x, mut cresce, mut antes, p) = (0.0, 0.0, 0.0, self.m.passo());
        let z = (0..self.v.len()).map(|i| {
            if self.risca(i) { x += RISCO; }
            let d = (mouse - (x + p / 2.0)).abs();
            let z = 1.0 + self.m.amplia * forca * if d < self.m.alcance { ((std::f32::consts::PI * d / self.m.alcance).cos() + 1.0) / 2.0 } else { 0.0 };
            let mais = p * (z - 1.0);
            cresce += mais; antes += mais * ((mouse - x) / p).clamp(0.0, 1.0); x += p;
            z
        }).collect();
        (cresce, antes, z)
    }
    /// `x`: o mouse na janela, que tem a largura `w`.
    fn ampliar(&mut self, x: f32, w: f32, forca: f32) {
        let (m, base) = (self.m, self.base());
        let z = if m.onde == Onde::Meio {
            // Posicao na dock sem aumento, para a conta nao correr atras de si mesma.
            let (c, a, z) = self.onda((x - w / 2.0) / m.tam + base / 2.0, forca);
            self.desliza = (c / 2.0 - a) * m.tam;
            z
        } else {
            // Num canto a borda fica parada: procura o ponto que o aumento leva ate o mouse.
            self.desliza = 0.0;
            let esq = m.onde == Onde::Esq;
            let alvo = if esq { (x - LADO) / m.tam - m.dentro() } else { base + m.dentro() - (w - LADO - x) / m.tam };
            let (mut a, mut b) = (0.0, base);
            for _ in 0..16 { let q = (a + b) / 2.0; let (c, antes, _) = self.onda(q, forca); if q + if esq { antes } else { antes - c } < alvo { a = q; } else { b = q; } }
            self.onda((a + b) / 2.0, forca).2
        };
        for (c, z) in self.v.iter_mut().zip(z) { c.zoom = z; }
    }
    /// A prateleira na janela, em pontos sem a escala da dock.
    fn prateleira(&self, w: f32) -> Area {
        let l = self.total() + self.m.dentro() * 2.0;
        let w = w / self.m.tam;
        let x = match self.m.onde { Onde::Esq => LADO / self.m.tam, Onde::Dir => w - LADO / self.m.tam - l, Onde::Meio => (w - l) / 2.0 + self.desliza / self.m.tam };
        area(x, 0.0, l, self.m.grossura)
    }
    /// O centro de cada celula, nas mesmas medidas da prateleira.
    fn centros(&self, w: f32) -> Vec<f32> {
        let mut x = self.prateleira(w).x + self.m.dentro();
        (0..self.v.len()).map(|i| { if self.risca(i) { x += RISCO; } let l = self.v[i].larg(&self.m); x += l; x - l / 2.0 }).collect()
    }
    fn em(&self, x: f32, w: f32) -> Option<usize> { let x = x / self.m.tam; self.centros(w).iter().zip(&self.v).position(|(c, v)| (x - c).abs() < v.larg(&self.m) / 2.0) }
    /// Muda de lugar, e cada vizinho parte de onde estava aos olhos. Devolve o novo lugar.
    fn trocar(&mut self, de: usize, para: usize, w: f32) -> usize {
        let antes: HashMap<String, f32> = self.v.iter().zip(self.centros(w)).map(|(c, x)| (c.chave.clone(), x)).collect();
        let mut c = self.v.remove(de);
        let quem = c.chave.clone();
        // Um programa aberto levado para o meio dos fixados fica fixo.
        c.grupo = Grupo::Fixo;
        self.v.insert(para, c);
        let agora = self.centros(w);
        for (c, x) in self.v.iter_mut().zip(agora) { if c.chave != quem { c.dx += antes[&c.chave] - x; } }
        para
    }
    fn fixos(&self) -> (usize, usize) { let a = self.v.iter().take_while(|c| c.grupo == Grupo::Comeco).count(); (a, a + self.v.iter().filter(|c| c.grupo == Grupo::Fixo).count()) }
    /// Quem esta aberto agora, em grupos. Verdadeiro se entrou ou saiu alguem.
    fn receber(&mut self, mut g: Vec<(String, Vec<isize>)>, abertos: bool) -> bool {
        let mut mudou = false;
        for c in self.v.iter_mut().filter(|c| !c.especial()) { c.janelas = g.iter().position(|x| x.0.eq_ignore_ascii_case(&c.chave)).map_or(vec![], |i| g.remove(i).1); if !c.janelas.is_empty() { c.pulando = None; } }
        self.v.retain(|c| { let fica = c.grupo != Grupo::Aberto || !c.janelas.is_empty() && abertos; mudou |= !fica; fica });
        if abertos { for (k, j) in g { let onde = self.v.iter().position(|c| c.grupo == Grupo::Ponta).unwrap_or(self.v.len()); let n = programas::nome(&k); let mut c = Celula::nova(&k, &n, Grupo::Aberto); c.janelas = j; self.v.insert(onde, c); mudou = true; } }
        mudou
    }

    fn pintar(&self, d: &Tela, w: f32, h: f32, desce: f32, t: &Tema) {
        let m = &self.m;
        let claro = ajustes::claro();
        let p = self.prateleira(w);
        let y = h - m.folga - m.grossura * m.tam + desce;
        let vidrado = vidro::fundo(d, area(p.x * m.tam, y, p.w * m.tam, p.h * m.tam), m.raio * m.tam, vidro::Papel::Dock);
        d.em(0.0, y, m.tam, || {
            // Com zero, o clique atravessaria a janela.
            if !vidrado { d.cheio(p, m.raio, ajustes::com_forca(ajustes::cor("ShelfColor").unwrap_or(if claro { 0xF0F0F2 } else { 0x303034 }), ajustes::num("ShelfOpacity").max(1.0 / 255.0))); }
            if ajustes::sim("ShowShelfBorder") && !vidrado { d.contorno(p, m.raio, tinta(if claro { 0x90FFFFFF } else { 0x50FFFFFF }), 1.0); }
            let ponto = ajustes::com_forca(ajustes::cor("IndicatorColor").unwrap_or(if claro { 0x1D1D1F } else { 0xFFFFFF }), 0.9);
            let x = self.centros(w);
            for i in 0..self.v.len() { if self.risca(i) { d.cheio(area(x[i] - self.v[i].larg(m) / 2.0 - RISCO / 2.0 - 0.5, 14.0, 1.0, m.grossura - 28.0), 0.0, tinta(if claro { 0x22000000 } else { 0x30FFFFFF })); } }
            // O arrastado passa na frente dos outros.
            for frente in [false, true] { for (c, x) in self.v.iter().zip(&x).filter(|c| (c.0.erguida > 0.0) == frente) { self.celula(d, c, *x, ponto, t); } }
        });
    }
    fn celula(&self, d: &Tela, c: &Celula, x: f32, ponto: Tinta, t: &Tema) {
        let m = &self.m;
        let pulo = c.pulando.map_or(0.0, |q| { let f = q.elapsed().as_secs_f32() % 0.64 / 0.32; let f = if f > 1.0 { 2.0 - f } else { f }; 26.0 * (1.0 - (1.0 - f) * (1.0 - f)) });
        let (lado, chao) = (50.0 * c.zoom * (1.0 + c.erguida), m.grossura - 1.0 - m.pe());
        let a = area(x + c.dx - lado / 2.0, chao - lado + c.dy - pulo, lado, lado);
        let k = lado / 50.0;
        if m.placa { d.cheio(a.folga(-2.0 * k), 12.0 * k, tinta(if ajustes::claro() { 0xFFFFFFFF } else { 0xFF3A3A3E })); }
        let q = if m.placa { a.folga(-8.0 * k) } else { a };
        let forca = if m.apaga && c.janelas.is_empty() && !c.especial() { 0.45 } else { 1.0 };
        if c.chave == INICIAR { iniciar(d, q); }
        else if let Some(i) = &c.icone { icones::por(d, i, q, forca); }
        let marcas = match m.pontos { Marcas::Nenhuma => 0, Marcas::Uma => c.janelas.len().min(1), Marcas::PorJanela => c.janelas.len().min(4) };
        let (l, g) = if m.marca == Marca::Traco { (16.0, 3.0) } else { (4.0, 4.0) };
        let y = m.grossura - 1.0 - ((m.pe() - 4.0) / 2.0).min(4.0) - g;
        for n in 0..marcas { d.cheio(area(x + c.dx - marcas as f32 * (l + 3.0) / 2.0 + 1.5 + n as f32 * (l + 3.0), y, l, g), 2.0, ponto); }
        if c.novas > 0 {
            let n = if c.novas > 99 { "99+".into() } else { c.novas.to_string() };
            let l = (d.medida(&n, 11.0, true) + 10.0).max(18.0) * k;
            let b = area(a.x + a.w + 4.0 * k - l, a.y - 3.0 * k, l, 18.0 * k);
            d.cheio(b, 9.0 * k, tinta(0xFFFF3B30));
            d.texto(&n, b, 11.0 * k, true, Lado::Meio, tinta(0xFFFFFFFF));
        }
        let _ = t;
    }
}
fn iniciar(d: &Tela, a: Area) {
    let k = a.w / 256.0;
    d.ladrilho(area(a.x + 14.0 * k, a.y + 14.0 * k, 228.0 * k, 228.0 * k), 52.0 * k, (0xFF4CC2FF, 0xFF0067C0));
    for (x, y) in [(66.0, 66.0), (132.0, 66.0), (66.0, 132.0), (132.0, 132.0)] { d.cheio(area(a.x + x * k, a.y + y * k, 58.0 * k, 58.0 * k), 0.0, tinta(0xFFFFFFFF)); }
}

// ---- A janela ----

const QUADRO: usize = 1; const BORDA: usize = 2; const LER: usize = 3; const LIXO: usize = 4; const NUMEROS: usize = 5; const DESISTIR: usize = 6; const PREVIA: usize = 8;
struct Dock { f: Fila, mon: Monitor, mouse: (f32, f32), sobre: bool, forca: f32, mexendo: bool, quando: Instant, desce: f32, de: f32, desde: Instant, guardada: bool, chamada: bool, tocou: bool, recolher: Option<Instant>, conferida: Instant, /** Onde o mouse estava na ultima conferida. */ parou: (i32, i32), /** De quanto em quanto tempo olha o mouse. */ ritmo: u32, /** Os avisos da Lixeira ja atendidos. */ lixo: u32, voltas: u32, menu: bool,
    preso: Option<(String, (f32, f32))>, pegada: f32, arrasta: bool, abertas: Vec<isize>, cheia: bool, dica: Option<usize>, /** Clicado: so volta a mostrar a previa depois que o mouse sair dele. */ mudo: Option<usize>, sobre_desde: Instant, longe: Option<Instant>, fechou: Option<String>, fosco: Option<vidro::Fosco>, /** O Windows nao aceitou o desfoque. */ sem_fosco: bool,
    /** A do monitor principal; as outras mostram so as janelas do monitor delas. */ mestra: bool, reservada: bool, refeita: u32 }
// Todas as docks, com a principal na frente.
thread_local! { static DOCKS: RefCell<Vec<(isize, RECT)>> = const { RefCell::new(vec![]) }; static NOTICIAS: RefCell<Noticias> = RefCell::default(); static GANCHOS: Cell<[isize; 4]> = const { Cell::new([0; 4]) }; }

/// O que chegou na central do Windows, e quando cada programa foi usado pela ultima vez.
#[derive(Default)]
struct Noticias { v: Vec<(String, String, i64)>, lendo: bool, usados: HashMap<String, i64>, comeco: i64 }
/// Avisos mais novos que o ultimo uso. Os de dias atras nao sao novidade.
fn contar(v: &[(String, String, i64)], ids: &[String], nome: &str, desde: i64) -> u32 { v.iter().filter(|a| a.2 > desde && (ids.iter().any(|i| i.eq_ignore_ascii_case(&a.0)) || a.1.to_lowercase() == nome.to_lowercase())).count() as u32 }

pub fn abrir() -> Option<Jan> {
    let j = abrir_em(principal()?, true)?;
    let g = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)];
    GANCHOS.set(g.map(|(a, b)| unsafe { SetWinEventHook(a, b, None, Some(visto), 0, 0, WINEVENT_OUTOFCONTEXT).0 as isize }));
    NOTICIAS.with_borrow_mut(|n| n.comeco = crate::files::pasta::agora() as i64 - 12 * 3600 * 10_000_000);
    sincronizar();
    Some(j)
}
pub fn refazer_lugares() { for d in DOCKS.with_borrow(|d| d.clone()) { com_em(Jan(d.0), |d, j| { d.reservada = false; d.reservar(j); }); } }
fn mestra() -> Jan { Jan(DOCKS.with_borrow(|d| d.first().map_or(0, |d| d.0))) }
pub fn outras() -> Vec<Jan> { DOCKS.with_borrow(|d| d.iter().skip(1).map(|d| Jan(d.0)).collect()) }
/// Uma dock em cada um dos outros monitores, se a pessoa quis. Confere tambem quando um deles e ligado ou desligado.
fn sincronizar() {
    let (Some(p), true) = (principal(), mestra().viva()) else { return };
    let quer: Vec<Monitor> = if ajustes::sim("DockEverywhere") { monitores().into_iter().filter(|m| m.area != p.area).collect() } else { vec![] };
    let ha: Vec<(isize, RECT)> = DOCKS.with_borrow(|d| d.iter().skip(1).copied().collect());
    for (j, r) in &ha { if !quer.iter().any(|m| m.area == *r && m.k == Jan(*j).k()) { Jan(*j).fechar(); } }
    for m in quer { if !ha.iter().any(|(j, r)| *r == m.area && Jan(*j).k() == m.k) { abrir_em(m, false); } }
}
/// Para onde a animacao leva uma janela: o icone dela, com o aumento do momento. Sem dock no monitor, `fim` se perde e quem pediu decide.
pub fn alvo(n: isize, area: RECT, fim: std::sync::mpsc::Sender<genio::Alvo>) {
    let Some(j) = DOCKS.with_borrow(|d| d.iter().find(|d| d.1 == area).map(|d| Jan(d.0))) else { return };
    com_em(j, move |d, j| { let _ = fim.send(d.alvo(n, j)); });
}
fn abrir_em(mon: Monitor, mestra: bool) -> Option<Jan> {
    let mut f = Fila { v: vec![], m: Medidas::ler(), desliza: 0.0 };
    montar(&mut f, &ajustes::fixos());
    let onde = lugar(&mon, &f.m);
    let q = Instant::now();
    let d = Dock { f, mon, mouse: (0.0, 0.0), sobre: false, forca: 0.0, mexendo: false, quando: q, desce: 0.0, de: 0.0, desde: q, guardada: false, chamada: false, tocou: false, recolher: None, conferida: q, parou: (i32::MIN, 0), ritmo: 60, lixo: 0, voltas: 0, menu: false, preso: None, pegada: 0.0, arrasta: false, abertas: vec![], cheia: false, dica: None, mudo: None, sobre_desde: q, longe: None, fechou: None, fosco: None, sem_fosco: false, mestra, reservada: false, refeita: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } };
    let j = peca::abrir(Molde { titulo: "MacBar Dock".into(), onde, k: mon.k, oculta: false, casa: CASA, ..Default::default() }, d).ok()?;
    DOCKS.with_borrow_mut(|d| if mestra { d.insert(0, (j.0, mon.area)) } else { d.push((j.0, mon.area)) });
    com_em(j, |d, j| d.reservar(j));
    j.avisar(LER);
    j.tempo(BORDA, 60); j.tempo(LIXO, 5000); j.tempo(NUMEROS, 4000);
    j.mostrar(false);
    Some(j)
}
pub fn principal() -> Option<Monitor> { let v = monitores(); v.iter().find(|m| m.area.left == 0 && m.area.top == 0).or(v.first()).copied() }
fn lugar(m: &Monitor, q: &Medidas) -> RECT { let h = (q.altura() * m.k) as i32; RECT { left: m.area.left, top: m.area.bottom - h, right: m.area.right, bottom: m.area.bottom } }
/// O Windows avisa de cada dica e menu que aparece: so interessam as janelas de programas.
unsafe extern "system" fn visto(_: HWINEVENTHOOK, e: u32, j: HWND, o: i32, f: i32, _: u32, _: u32) {
    if o != 0 || f != 0 || e == EVENT_OBJECT_SHOW && !programas::pode_ser(j.0 as isize) { return; }
    for d in DOCKS.with_borrow(|d| d.clone()) { Jan(d.0).tempo(LER, 80); }
}
/// Poe os fixados e o que fica nas pontas, aproveitando os que ja estao ali.
pub fn montar(f: &mut Fila, fixos: &[Fixo]) {
    let mut velhas = std::mem::take(&mut f.v);
    let mut pegar = |chave: &str, nome: &dyn Fn() -> String, g: Grupo| { let mut c = velhas.iter().position(|c| c.chave.eq_ignore_ascii_case(chave)).map_or_else(|| Celula::nova(chave, &nome(), g), |i| velhas.remove(i)); c.grupo = g; c };
    let mut v = vec![];
    if ajustes::sim("ShowStart") { let mut c = pegar(INICIAR, &String::new, Grupo::Comeco); c.nome = tr("Iniciar").into(); v.push(c); }
    // No lugar do Explorador atende o MacFiles.
    for x in fixos { v.push(pegar(&x.chave, &|| if x.nome.is_empty() || programas::e_explorer(&x.chave) { programas::nome(&x.chave) } else { x.nome.clone() }, Grupo::Fixo)); }
    let mut ponta = vec![];
    for p in ajustes::pastas() { let c = p.em("Path").and_then(|p| p.txt()).unwrap_or(""); let mut x = pegar(c, &|| programas::nome(c), Grupo::Ponta); x.pasta = true; ponta.push(x); }
    if ajustes::sim("ShowTrash") { let mut c = pegar(LIXEIRA, &String::new, Grupo::Ponta); c.nome = tr("Lixeira").into(); ponta.push(c); }
    v.extend(velhas.into_iter().filter(|c| c.grupo == Grupo::Aberto));
    v.extend(ponta);
    f.v = v;
}
/// Le os icones que faltam, em outra linha.
fn vestir(j: Jan, f: &Fila, k: f32, todos: bool) {
    let px = icones::maior(f.m.tam * 50.0, f.m.amplia, k);
    let v: Vec<(String, String)> = f.v.iter().filter(|c| (todos || c.icone.is_none()) && c.chave != INICIAR).map(|c| (c.chave.clone(), c.nome.clone())).collect();
    if v.is_empty() { return; }
    crate::casco::em_outra_linha(move || for (c, n) in v { if let Some(i) = icones::ler(&c, &n, px) { super::entregar(Box::new(move || com_em(j, move |d, j| { if let Some(x) = d.f.v.iter_mut().find(|x| x.chave == c) { x.icone = Some(i); } j.redesenhar(); }))); } });
}
type Recado = Box<dyn FnOnce(&mut Dock, Jan)>;
// De cada programa, as janelas que o ultimo clique minimizou.
thread_local! { static JUNTAS: RefCell<Vec<(String, Vec<isize>)>> = const { RefCell::new(vec![]) }; }
thread_local! { static RECADOS: RefCell<Vec<(isize, Recado)>> = const { RefCell::new(vec![]) }; }
const RECADO: usize = 7;
/// De fora da dock: chega nela com o estado livre.
fn com_em(j: Jan, f: impl FnOnce(&mut Dock, Jan) + 'static) { if j.viva() { RECADOS.with_borrow_mut(|r| r.push((j.0, Box::new(f)))); j.avisar(RECADO); } }
/// Uma dock mudou os fixados ou as pontas: as outras acompanham.
fn repassar(de: Jan) { for d in DOCKS.with_borrow(|d| d.clone()) { if d.0 != de.0 { com_em(Jan(d.0), |d, j| { montar(&mut d.f, &ajustes::fixos()); d.ler(j); vestir(j, &d.f, d.mon.k, false); d.andar(j); }); } } }
/// Poe um programa no fim dos fixados.
pub fn fixar(chave: String, nome: String) { com_em(mestra(), |d, j| { let mut v = d.fixados(); if v.iter().any(|f| f.chave.eq_ignore_ascii_case(&chave)) { return; } v.push(Fixo { chave, nome }); ajustes::por_fixos(&v); montar(&mut d.f, &v); vestir(j, &d.f, d.mon.k, false); d.ler_e_andar(j); repassar(j); }); }
/// Os ajustes mudaram.
pub fn acertar() { for d in DOCKS.with_borrow(|d| d.clone()) { com_em(Jan(d.0), |d, j| { d.f.m = Medidas::ler(); montar(&mut d.f, &ajustes::fixos()); d.situar(j); d.ler(j); vestir(j, &d.f, d.mon.k, true); d.andar(j); }); } sincronizar(); }

impl Dock {
    fn w(&self) -> f32 { (self.mon.area.right - self.mon.area.left) as f32 / self.mon.k }
    fn situar(&mut self, j: Jan) {
        if let Some(m) = principal().filter(|_| self.mestra) { self.mon = m; }
        DOCKS.with_borrow_mut(|d| for d in d.iter_mut().filter(|d| d.0 == j.0) { d.1 = self.mon.area; });
        j.escala(self.mon.k); j.por(lugar(&self.mon, &self.f.m)); self.reservar(j);
    }
    /// Se ela nunca se esconde, as janelas maximizadas terminam acima dela, como no Mac.
    fn reservar(&mut self, j: Jan) {
        let (m, a) = (&self.f.m, self.mon.area);
        let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: j.h(), uEdge: ABE_BOTTOM, rc: RECT { top: a.bottom - ((m.grossura * m.tam + 2.0 * m.folga) * self.mon.k) as i32, ..a }, ..Default::default() };
        if topo::de_verdade() && ajustes::txt("DockHiding") == "Never" { if !std::mem::replace(&mut self.reservada, true) { topo::pedir_lugar(ABM_NEW, &mut d); } topo::pedir_lugar(ABM_SETPOS, &mut d); }
        else if std::mem::take(&mut self.reservada) { topo::pedir_lugar(ABM_REMOVE, &mut d); }
    }
    fn alvo(&self, n: isize, j: Jan) -> genio::Alvo {
        let (m, a, k, w) = (&self.f.m, self.mon.area, self.mon.k, self.w());
        // Acabou de abrir: a dock ainda nao a viu.
        let i = self.f.v.iter().position(|c| c.janelas.contains(&n)).or_else(|| { let q = programas::chave_guardada(n); self.f.v.iter().position(|c| !q.is_empty() && c.chave.eq_ignore_ascii_case(&q)) });
        let (x, z) = i.map_or_else(|| { let p = self.f.prateleira(w); (p.x + p.w / 2.0, 1.0) }, |i| (self.f.centros(w)[i], self.f.v[i].zoom));
        // Com a dock escondida, a janela entra pela borda da tela.
        let y = if self.guardada { a.bottom } else { a.bottom - (((1.0 + m.pe() + 25.0 * z) * m.tam + m.folga) * k) as i32 };
        genio::Alvo { em: POINT { x: a.left + (x * m.tam * k) as i32, y }, w: (44.0 * m.tam * k) as f64, atras: self.fosco.as_ref().map_or(j.0, |f| f.j.0) }
    }
    fn fixados(&self) -> Vec<Fixo> { self.f.v.iter().filter(|c| c.grupo == Grupo::Fixo).map(|c| Fixo { chave: c.chave.clone(), nome: c.nome.clone() }).collect() }
    fn ler(&mut self, j: Jan) {
        if self.arrasta { return; }
        self.abertas = programas::abertas();
        programas::so_vivas(&self.abertas);
        if !self.mestra { let q = self.mon.h; self.abertas.retain(|n| unsafe { MonitorFromWindow(alheias::h(*n), MONITOR_DEFAULTTONEAREST).0 as isize } == q); }
        let mut g: Vec<(String, Vec<isize>)> = vec![];
        for n in &self.abertas { let c = programas::chave_guardada(*n); if c.is_empty() { continue; } match g.iter_mut().find(|x| x.0.eq_ignore_ascii_case(&c)) { Some(x) => x.1.push(*n), None => g.push((c, vec![*n])) } }
        if self.f.receber(g, ajustes::sim("ShowRunning")) { vestir(j, &self.f, self.mon.k, false); self.andar(j); } else if self.fosco.is_none() && ajustes::sim("Blur") { self.andar(j); }
        j.redesenhar();
    }
    /// Quadro a quadro so enquanto algo se mexe.
    fn andar(&mut self, j: Jan) { if !self.mexendo { self.mexendo = true; self.quando = Instant::now(); j.tempo(QUADRO, 10); } }
    fn quadro(&mut self, j: Jan) {
        let dt = self.quando.elapsed().as_secs_f32().min(0.1);
        self.quando = Instant::now();
        let alvo = if self.sobre && !self.arrasta && !self.menu && !self.guardada { 1.0 } else { 0.0 };
        self.forca += (alvo - self.forca) * (1.0 - (-dt / 0.05).exp());
        if (alvo - self.forca).abs() < 0.004 { self.forca = alvo; }
        self.f.ampliar(self.mouse.0, self.w(), self.forca);
        // Os icones crescem debaixo do mouse parado.
        if self.sobre && !self.arrasta { self.mirar(j); }
        let solta = self.arrastar(dt);
        let (fim, dura) = (if self.guardada { self.f.m.escondida() } else { 0.0 }, ajustes::num("SlideTime").max(1.0) / 1000.0);
        let p = (self.desde.elapsed().as_secs_f32() / dura).min(1.0);
        self.desce = self.de + (fim - self.de) * (1.0 - (1.0 - p).powi(3));
        let pula = self.f.v.iter().any(|c| c.pulando.is_some());
        self.embacar(j);
        if self.forca == alvo && p >= 1.0 && !solta && !pula { self.mexendo = false; j.parar(QUADRO); }
        j.redesenhar();
    }
    /// Verdadeiro enquanto algum icone ainda caminha para o lugar dele.
    fn arrastar(&mut self, dt: f32) -> bool {
        let ate = |v: f32, a: f32, k: f32| if (a - v).abs() < 0.004 { a } else { v + (a - v) * k };
        let (k, w, tam, m) = (1.0 - (-dt / 0.07).exp(), self.w(), self.f.m.tam, self.mouse);
        let centros = self.f.centros(w);
        let mut anda = false;
        for (c, x) in self.f.v.iter_mut().zip(centros) {
            match &self.preso { Some((q, p)) if self.arrasta && *q == c.chave => { c.erguida = ate(c.erguida, 0.14, k); c.dx = m.0 / tam - self.pegada - x; c.dy = ((m.1 - p.1) / tam).clamp(-45.0, 6.0); anda |= c.erguida != 0.14; }
                _ => if c.dx != 0.0 || c.dy != 0.0 || c.erguida != 0.0 { c.dx = ate(c.dx, 0.0, k); c.dy = ate(c.dy, 0.0, k); c.erguida = ate(c.erguida, 0.0, k); anda = true; } }
        }
        anda
    }
    /// O desfoque segue a prateleira, um tico para dentro: termina embaixo do contorno.
    fn embacar(&mut self, j: Jan) {
        if !ajustes::sim("Blur") || vidro::ligado(vidro::Papel::Dock) || self.sem_fosco { self.fosco = None; return; }
        if self.fosco.is_none() { match vidro::Fosco::novo() { Ok(f) => self.fosco = Some(f), Err(_) => { self.sem_fosco = true; return; } } }
        let Some(f) = &self.fosco else { return };
        if self.cheia || self.guardada && self.desce >= self.f.m.escondida() - 0.5 { return f.esconder(); }
        let (m, p, a, k) = (&self.f.m, self.f.prateleira(self.w()), self.mon.area, self.mon.k);
        let dentro = m.tam / 2.0;
        let x = a.left as f32 + (p.x * m.tam + dentro) * k;
        let y = a.bottom as f32 - (m.grossura * m.tam + m.folga - self.desce - dentro) * k;
        let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + (p.w * m.tam - 2.0 * dentro) * k).round() as i32, bottom: (y + (m.grossura * m.tam - 2.0 * dentro) * k).round() as i32 };
        f.situar(j, r, (m.raio * m.tam - dentro).max(0.0) * k);
    }
    fn sob(&self) -> Option<usize> { if self.mouse.1 < self.f.m.altura() - (self.f.m.grossura * self.f.m.tam + self.f.m.folga + self.f.m.sobra()) { return None; } self.f.em(self.mouse.0, self.w()) }
    /// O icone embaixo do mouse, que pode ter mudado.
    fn mirar(&mut self, j: Jan) { let i = self.sob(); if i != self.dica { self.dica = i; self.mudo = self.mudo.filter(|m| Some(*m) == i); self.sobre_desde = Instant::now(); j.tempo(PREVIA, 40); } }
    fn puxar(&mut self) {
        let Some((quem, de)) = self.preso.clone() else { return };
        let w = self.w();
        let Some(i) = self.f.v.iter().position(|c| c.chave == quem) else { return };
        if self.f.v[i].especial() || ajustes::sim("LockDock") { return; }
        if !self.arrasta { if (self.mouse.0 - de.0).abs() < 8.0 { return; } self.arrasta = true; self.pegada = de.0 / self.f.m.tam - self.f.centros(w)[i]; }
        let (a, b) = self.f.fixos();
        let comeca = self.f.prateleira(w).x + self.f.m.dentro() + a as f32 * self.f.m.passo();
        let n = ((self.mouse.0 / self.f.m.tam - comeca) / self.f.m.passo()).floor() as i32;
        if self.f.v[i].grupo == Grupo::Fixo { let p = a + n.clamp(0, (b - a) as i32 - 1) as usize; if p != i { self.f.trocar(i, p, w); } }
        else if n < (b - a) as i32 { self.f.trocar(i, a + n.clamp(0, (b - a) as i32) as usize, w); }
    }
    fn soltar(&mut self, j: Jan) { self.preso = None; if std::mem::take(&mut self.arrasta) { ajustes::por_fixos(&self.fixados()); j.tempo(LER, 80); repassar(j); } self.andar(j); }
    /// Acima do maior icone, em pontos a partir da borda da tela.
    fn acima(&self) -> f32 { let m = &self.f.m; m.grossura * m.tam + m.folga + m.sobra() + 10.0 }
    fn centro(&self, i: usize) -> f32 { self.f.centros(self.w())[i] * self.f.m.tam }
    fn calar(&mut self) { self.mudo = self.dica; self.longe = None; peca::adiar(previas::fechar); }
    /// Roda so com o mouse na dock ou com a previa aberta.
    fn previas(&mut self, j: Jan) {
        let aberta = previas::dona();
        let serve = |i: &usize| Some(*i) != self.mudo && self.f.v.get(*i).is_some_and(|c| !c.especial() && !c.janelas.is_empty());
        if !ajustes::sim("WindowPreviews") || self.guardada || self.menu || self.preso.is_some() { if aberta.is_some() { peca::adiar(previas::fechar); } }
        else if let Some(i) = self.dica.filter(serve) {
            self.longe = None;
            let c = &self.f.v[i];
            // Com uma aberta, passar para o vizinho troca quase na hora.
            let espera = if aberta.is_none() { ajustes::num("PreviewDelay") as u128 } else { 80 };
            if aberta.as_ref() == Some(&c.chave) || self.sobre_desde.elapsed().as_millis() >= espera {
                let (k, v, q, m) = (c.chave.clone(), c.janelas.clone(), c.icone.clone(), self.mon);
                let (x, b) = (m.area.left + (self.centro(i) * m.k) as i32, m.area.bottom - (self.acima() * m.k) as i32);
                peca::adiar(move || previas::abrir(&k, v, q, m, x, b));
            }
        } else if aberta.is_some() {
            let caminho = ((self.f.m.sobra() + 10.0) * self.mon.k) as i32;
            if self.dica.is_none() && previas::segura(mouse(), caminho) { self.longe = None; } else if self.longe.get_or_insert_with(Instant::now).elapsed().as_millis() >= 250 { self.longe = None; peca::adiar(previas::fechar); }
        }
        if self.dica.is_none() && aberta.is_none() { j.parar(PREVIA); }
    }
    fn abrir_um(&mut self, i: usize, j: Jan) { let c = &mut self.f.v[i]; let k = c.chave.clone(); if ajustes::sim("Bounce") && !c.especial() { c.pulando = Some(Instant::now()); j.tempo(DESISTIR, 8000); self.andar(j); } peca::adiar(move || programas::abrir(&k)); }
    fn ativar(&mut self, i: usize, j: Jan) {
        let c = &self.f.v[i];
        if c.chave == INICIAR { return peca::adiar(|| super::iniciar::clicar(true)); }
        if c.pasta { let (k, n, m, b) = (c.chave.clone(), c.nome.clone(), self.mon, (self.mon.area.bottom - self.mon.area.top) as f32 / self.mon.k - self.acima()); let x = self.centro(i); return peca::adiar(move || pilha::abrir(k, n, m, x, b)); }
        if c.especial() || c.janelas.is_empty() { return self.abrir_um(i, j); }
        // Sem outra janela para assumir, o Windows segue dando a minimizada como a que esta em uso.
        let f = unsafe { GetForegroundWindow().0 as isize };
        let v = c.janelas.clone();
        if v.contains(&f) && !programas::fora(f) { match ajustes::txt("ClickActive").as_str() { "Minimize" => { let v: Vec<isize> = v.into_iter().filter(|n| !programas::fora(*n)).collect(); JUNTAS.with_borrow_mut(|g| { g.retain(|g| g.0 != c.chave); g.push((c.chave.clone(), v.clone())); }); for n in v { programas::minimizar(n); } } "Cycle" => { let n = *v.last().unwrap(); peca::adiar(move || programas::trazer(n)); } _ => {} } }
        else if let Some(n) = v.iter().copied().find(|n| !programas::fora(*n)) { peca::adiar(move || programas::trazer(n)); }
        // As que um clique guardou juntas voltam juntas, a da frente por ultimo.
        else {
            let g = JUNTAS.with_borrow_mut(|g| g.extract_if(.., |g| g.0 == c.chave).last()).map(|g| g.1).unwrap_or_default();
            let mut t: Vec<isize> = g.into_iter().filter(|n| v.contains(n)).collect();
            if t.is_empty() { t.push(v[0]); }
            peca::adiar(move || for n in t.into_iter().rev() { programas::trazer(n); });
        }
    }

    // ---- Esconder quando uma janela encosta ----

    /// O mouse e olhado o tempo todo, que e barato, para nao perder um toque rapido na borda; as janelas, so de vez em quando.
    fn vigiar(&mut self, j: Jan) {
        let (c, m, k) = (mouse(), self.mon.area, self.mon.k);
        let borda = c.x >= m.left && c.x < m.right && c.y >= m.bottom - 4 && c.y < m.bottom;
        self.tocou |= self.guardada && borda;
        // Longe da borda de baixo nao ha toque rapido para perder.
        let ritmo = if !self.guardada { 60 } else if borda || c.x >= m.left && c.x < m.right && (m.bottom - 500..m.bottom).contains(&c.y) { 15 } else { 45 };
        if ritmo != self.ritmo { self.ritmo = ritmo; j.tempo(BORDA, ritmo); }
        // Com o mouse parado, so outra janela pode mudar algo aqui.
        let quieto = (c.x, c.y) == self.parou && !self.tocou && (self.guardada || self.recolher.is_none());
        if self.conferida.elapsed().as_millis() < if self.tocou { 50 } else if quieto { 400 } else { 120 } { return; }
        self.parou = (c.x, c.y);
        self.conferida = Instant::now();
        let (q, tam) = (&self.f.m, self.f.m.tam);
        let p = self.f.prateleira(self.w());
        let alto = ((q.grossura * tam + q.folga) * k) as i32;
        let e = m.left + (p.x * tam * k) as i32;
        let zona = RECT { left: e, right: e + (p.w * tam * k) as i32, top: m.bottom - alto, bottom: m.bottom };
        let topo = zona.top - if self.forca > 0.0 { ((q.sobra() + 2.0) * k) as i32 } else { 0 };
        let quente = tem(RECT { top: topo, ..zona }, c.x, c.y);
        let cobre = match ajustes::txt("DockHiding").as_str() { "Always" => true, "Never" => false, _ => self.abertas.iter().any(|n| !programas::minimizada(*n) && unsafe { IsWindowVisible(alheias::h(*n)).as_bool() } && programas::encosta(programas::quadro(*n), zona)) };
        // Escondida, aparece com um toque na borda de baixo, e fica enquanto o mouse estiver na altura dela.
        if self.guardada { self.chamada = self.tocou; } else if c.y < topo || c.y >= m.bottom || c.x < m.left || c.x >= m.right { self.chamada = false; }
        let quer = if self.guardada { self.chamada } else { quente || self.chamada };
        self.tocou = false;
        let some = cobre && !quer && !self.menu && self.preso.is_none() && previas::dona().is_none() && pilha::aberta().is_none() && !(ajustes::sim("ShowWithStart") && super::iniciar::aberto());
        if !some { self.recolher = None; } else if self.recolher.is_none() { self.recolher = Some(self.conferida); }
        let some = some && (self.guardada || self.recolher.is_some_and(|q| q.elapsed().as_millis() as f32 >= ajustes::num("HideDelay")));
        self.cheia = ajustes::sim("HideInFullscreen") && programas::tela_cheia(m, &self.abertas);
        self.guardar(some || self.cheia, j);
    }
    fn guardar(&mut self, sim: bool, j: Jan) {
        if sim == self.guardada { return; }
        self.guardada = sim; self.de = self.desce; self.desde = Instant::now();
        // Outro programa pode ter passado por cima enquanto ela estava escondida.
        if !sim { unsafe { let _ = SetWindowPos(j.h(), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE); } }
        self.andar(j);
    }
    fn numeros(&mut self, j: Jan) {
        let liga = ajustes::sim("ShowBadges");
        // Ler a central pode demorar: vale o que chegou da ultima vez.
        if liga && self.mestra && !NOTICIAS.with_borrow_mut(|n| std::mem::replace(&mut n.lendo, true)) { crate::casco::em_outra_linha(|| { let v = avisos::resumo(); super::entregar(Box::new(move || { NOTICIAS.with_borrow_mut(|n| { n.v = v; n.lendo = false; }); for d in DOCKS.with_borrow(|d| d.clone()) { com_em(Jan(d.0), |d, j| d.somar(j)); } })); }); }
        else if !liga { self.somar(j); }
    }
    fn somar(&mut self, j: Jan) {
        let (liga, f) = (ajustes::sim("ShowBadges"), unsafe { GetForegroundWindow().0 as isize });
        let mut mudou = false;
        for c in &mut self.f.v {
            let n = if !liga || c.especial() { 0 } else {
                // No navegador o numero do titulo e da aba aberta.
                let titulo = if programas::navegador(&c.chave) { 0 } else { c.janelas.iter().map(|n| programas::novidades(&programas::titulo(*n), &c.nome)).max().unwrap_or(0) };
                let ids: Vec<String> = c.janelas.iter().map(|n| programas::identidade(*n)).filter(|i| !i.is_empty()).chain([c.chave.clone()]).collect();
                titulo.max(NOTICIAS.with_borrow_mut(|n| {
                    // Em uso agora: o que chegou ate aqui ja foi visto.
                    if c.janelas.contains(&f) { n.usados.insert(c.chave.clone(), crate::files::pasta::agora() as i64); }
                    contar(&n.v, &ids, &c.nome, n.usados.get(&c.chave).copied().unwrap_or(n.comeco))
                }))
            };
            mudou |= n != c.novas; c.novas = n;
        }
        if mudou { j.redesenhar(); }
    }

    // ---- O botao direito ----

    fn opcoes(&self, i: Option<usize>) -> Vec<(&'static str, String, Op)> {
        let s = |t: &str| t.to_string();
        let Some(i) = i else {
            let trava = ajustes::sim("LockDock");
            return vec![("mission", s("Mission Control"), Op::Missao), ("tasks", s("MacTask"), Op::Tarefas), ("gear", s(tr("Configurações do Windows")), Op::Configurar), ("terminal", s("Terminal"), Op::Terminal), ("run", s(tr("Executar…")), Op::Executar), ("", s(""), Op::Nada),
                ("sliders", s(tr("Ajustes do MacBar…")), Op::Ajustes),
                (if trava { "unlock" } else { "lock" }, s(if trava { tr("Destravar ordem dos ícones") } else { tr("Travar ordem dos ícones") }), Op::Travar)];
        };
        let c = &self.f.v[i];
        let nada = || ("", String::new(), Op::Nada);
        if c.especial() {
            let mut v = vec![("open", s(if c.pasta { tr("Abrir pasta") } else { tr("Abrir") }), Op::Abrir(i))];
            if c.chave == LIXEIRA { v.push(("trash", s(tr("Esvaziar Lixeira…")), Op::Esvaziar)); }
            if c.pasta {
                let (l, n) = pilha::modo(&c.chave);
                let m = |sim: bool, t: &str| if sim { format!("{t}  ✓") } else { t.to_string() };
                v.extend([nada(), ("speed", m(l.is_none(), tr("Leque ou grade, o que couber")), Op::Pasta(i, "View", "Auto")), ("layers", m(l == Some(true), tr("Sempre em leque")), Op::Pasta(i, "View", "Fan")), ("apps", m(l == Some(false), tr("Sempre em grade")), Op::Pasta(i, "View", "Grid")),
                    nada(), ("clock", m(!n, tr("Mais recentes primeiro")), Op::Pasta(i, "Sort", "Recent")), ("tag", m(n, tr("Em ordem alfabética")), Op::Pasta(i, "Sort", "Name"))]);
            }
            v.extend([nada(), ("unpin", s(tr("Remover do Dock")), Op::Tirar(i))]);
            return v;
        }
        let mut v: Vec<_> = c.janelas.iter().map(|n| ("window", programas::titulo(*n), Op::Trazer(*n))).collect();
        let aberto = !v.is_empty();
        v.extend([nada(), if aberto { ("newwindow", s(tr("Nova janela")), Op::Abrir(i)) } else { ("open", s(tr("Abrir")), Op::Abrir(i)) }, ("picture", s(tr("Trocar Ícone…")), Op::Icone(i))]);
        if !matches!(super::nomes::olhar(&c.chave, &c.nome).0, super::nomes::Fonte::Sozinho) { v.push(("restart", s(tr("Voltar ao Ícone Automático")), Op::Sozinho(i))); }
        v.push(if c.grupo == Grupo::Fixo { ("unpin", s(tr("Remover do Dock")), Op::Tirar(i)) } else { ("pin", s(tr("Manter no Dock")), Op::Fixar(i)) });
        if aberto { v.push(("close", s(tr("Encerrar")), Op::Encerrar(i))); }
        v
    }
    fn fazer(&mut self, o: Op, j: Jan) {
        match o {
            Op::Nada => {}
            Op::Abrir(i) => if i < self.f.v.len() { self.abrir_um(i, j) },
            Op::Trazer(n) => peca::adiar(move || programas::trazer(n)),
            Op::Encerrar(i) => if let Some(c) = self.f.v.get(i) { for n in &c.janelas { programas::encerrar(*n); } },
            Op::Fixar(i) => if i < self.f.v.len() { let (_, b) = self.f.fixos(); let w = self.w(); self.f.trocar(i, b, w); ajustes::por_fixos(&self.fixados()); self.ler(j); self.andar(j); repassar(j); },
            Op::Tirar(i) => { let Some(c) = self.f.v.get(i) else { return };
                if c.chave == INICIAR { ajustes::por("ShowStart", J::Sim(false)); } else if c.chave == LIXEIRA { ajustes::por("ShowTrash", J::Sim(false)); }
                else if c.pasta { let k = c.chave.clone(); let mut v = ajustes::pastas(); v.retain(|p| p.em("Path").and_then(|p| p.txt()) != Some(&k)); ajustes::por_pastas(v); }
                else { self.f.v.remove(i); ajustes::por_fixos(&self.fixados()); repassar(j); return self.ler_e_andar(j); }
                let v = self.fixados(); montar(&mut self.f, &v); self.andar(j); repassar(j); }
            Op::Pasta(i, c, v) => if let Some(x) = self.f.v.get(i) { pilha::por_modo(&x.chave, c, v); },
            Op::Travar => ajustes::por("LockDock", J::Sim(!ajustes::sim("LockDock"))),
            Op::Missao => peca::adiar(super::missao::alternar),
            Op::Ajustes => super::opcoes::abrir(),
            Op::Icone(i) => if let Some(c) = self.f.v.get(i) { let q = (c.chave.clone(), c.nome.clone()); peca::adiar(move || super::trocar::abrir(Some(q))); },
            Op::Sozinho(i) => if let Some(c) = self.f.v.get(i) { super::nomes::escolher(&c.chave, &c.nome, None); peca::adiar(acertar); },
            Op::Tarefas => crate::casa::pedir_task(),
            Op::Configurar => crate::casco::abrir("ms-settings:"),
            Op::Terminal => crate::casco::abrir("wt.exe"),
            Op::Executar => { crate::casa::pedir_executar(); }
            Op::Esvaziar => peca::adiar(|| unsafe { crate::andamento::comecar(crate::obra::Obra::Esvaziar, vec![], false); }),
        }
    }
    fn ler_e_andar(&mut self, j: Jan) { self.ler(j); self.andar(j); }
}
#[derive(Clone, Copy)]
enum Op { Nada, Abrir(usize), Trazer(isize), Encerrar(usize), Fixar(usize), Tirar(usize), Pasta(usize, &'static str, &'static str), Travar, Missao, Tarefas, Configurar, Terminal, Executar, Esvaziar, Ajustes, Icone(usize), Sozinho(usize) }

impl Peca for Dock {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) { if d.imagens.borrow().len() > self.f.v.len() * 2 + 20 { d.imagens.borrow_mut().clear(); } self.f.pintar(d, w, h, self.desce, &ajustes::tema()); }
    fn dica(&self) -> Option<(String, Area)> {
        // Com janelas abertas, a previa ja mostra os titulos.
        let i = self.dica.filter(|_| ajustes::sim("ShowNames") && self.preso.is_none() && !self.menu)?;
        let (c, x, m) = (self.f.v.get(i)?, *self.f.centros(self.w()).get(i)?, &self.f.m);
        Some((c.nome.clone(), area(x * m.tam - 1.0, m.altura() - m.folga - m.grossura * m.tam - m.sobra() - 26.0, 2.0, 1.0)))
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(QUADRO) => self.quadro(j),
            E::Tempo(BORDA) => self.vigiar(j),
            E::Tempo(LER) => { j.parar(LER); self.ler(j); vestir(j, &self.f, self.mon.k, false); }
            E::Tempo(LIXO) => { self.embacar(j); if self.mestra { peca::adiar(sincronizar); }
                if self.mestra && principal().is_some_and(|m| m.area != self.mon.area || m.k != self.mon.k) { self.situar(j); vestir(j, &self.f, self.mon.k, true); } let agora = crate::casco::LIXEIRA_MUDOU.load(std::sync::atomic::Ordering::SeqCst); self.voltas += 1; let pergunta = agora == 0 || agora != self.lixo || self.voltas % 12 == 0; self.lixo = agora; if let Some(c) = self.f.v.iter_mut().find(|c| c.chave == LIXEIRA && (pergunta || c.cheia.is_none())) { let cheia = Some(crate::casco::lixeira_cheia()); if c.cheia != cheia { c.cheia = cheia; c.icone = None; vestir(j, &self.f, self.mon.k, false); } } }
            E::Tempo(NUMEROS) => self.numeros(j),
            E::Tempo(PREVIA) => self.previas(j),
            E::Tempo(DESISTIR) => { j.parar(DESISTIR); for c in &mut self.f.v { c.pulando = None; } j.redesenhar(); }
            E::Tempo(RECADO) => for (_, f) in RECADOS.with_borrow_mut(|r| r.extract_if(.., |r| r.0 == j.0).collect::<Vec<_>>()) { f(self, j); },
            E::Move(x, y) => { self.mouse = (x, y); if !self.sobre { genio::aquecer(); } self.sobre = true; self.mirar(j); self.puxar(); self.andar(j); }
            E::Saiu => { self.sobre = false; self.dica = None; self.mudo = None; self.andar(j); }
            E::Desce(x, y, _) => { self.mouse = (x, y); self.calar(); self.fechou = pilha::aberta(); pilha::fechar(); self.preso = self.sob().map(|i| (self.f.v[i].chave.clone(), (x, y))); }
            E::Sobe(x, y) => { self.mouse = (x, y); let q = if self.arrasta { None } else { self.preso.clone() }; self.soltar(j); if let Some(i) = self.sob().filter(|i| q.is_some_and(|q| q.0 == self.f.v[*i].chave && self.fechou.as_ref() != Some(&q.0))) { self.ativar(i, j); } }
            E::Meio(x, y) => { self.mouse = (x, y); if ajustes::sim("MiddleClickOpens") { if let Some(i) = self.sob().filter(|i| !self.f.v[*i].especial()) { self.abrir_um(i, j); } } }
            E::Direito(x, y) => {
                self.mouse = (x, y);
                self.calar(); pilha::fechar();
                let v = self.opcoes(self.sob());
                self.menu = true; self.andar(j);
                peca::adiar(move || { let ops: Vec<Op> = v.iter().map(|o| o.2).collect(); let itens: Vec<Item> = limpar(v.into_iter().enumerate().map(|(i, (d, t, _))| if t.is_empty() { risco() } else { Item { ponta: if d == "mission" { super::tecla::nome(&ajustes::txt("MissionHotkey")) } else { String::new() }, ..item(desenhos::de(d), t, false, Fazer::Escolha(i)) } }).collect()); let r = menu(itens); com_em(j, move |d, j| { d.menu = false; d.sobre = false; d.andar(j); if let Some(i) = r { d.fazer(ops[i], j); } }); });
            }
            E::Tema => self.andar(j),
            E::Cru(WM_DESTROY, ..) => { if self.mestra { for g in GANCHOS.replace([0; 4]) { unsafe { let _ = UnhookWinEvent(HWINEVENTHOOK(g as *mut _)); } } } if std::mem::take(&mut self.reservada) { topo::pedir_lugar(ABM_REMOVE, &mut APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: j.h(), ..Default::default() }); } DOCKS.with_borrow_mut(|d| d.retain(|d| d.0 != j.0)); RECADOS.with_borrow_mut(|r| r.retain(|r| r.0 != j.0)); }
            E::Cru(m, w, _) if m == self.refeita => if w != super::bandeja::NOSSO { self.reservada = false; self.reservar(j); },
            _ => return false,
        }
        true
    }
}

pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    struct F { f: Fila, w: f32 }
    impl Peca for F { fn pintar(&mut self, d: &Tela, w: f32, h: f32) { self.w = w; self.f.pintar(d, w, h, 0.0, &ajustes::tema()); } }
    let mut f = Fila { v: vec![], m: Medidas::ler(), desliza: 0.0 };
    montar(&mut f, &ajustes::fixos());
    let px = icones::maior(f.m.tam * 50.0, f.m.amplia, k);
    for c in &mut f.v { c.icone = icones::ler(&c.chave, &c.nome, px); }
    for (i, c) in f.v.iter_mut().filter(|c| c.grupo == Grupo::Fixo).enumerate() { if i % 3 == 0 { c.janelas = vec![1, 2]; } if i == 2 { c.novas = 7; } }
    let (w, h) = (1100.0, f.m.altura().ceil());
    let mut p = F { f, w };
    let fundo = if tom == "claro" { 0xFFBCD3E8 } else { 0xFF27405A };
    peca::foto(&format!("{destino}\\dock-parada-{tom}.bmp"), &mut p, w, h, k, fundo)?;
    p.f.ampliar(w / 2.0 - 60.0, w, 1.0);
    peca::foto(&format!("{destino}\\dock-mouse-{tom}.bmp"), &mut p, w, h, k, fundo)?;
    p.f.m = Medidas { pontas: 28.0, raio: 20.0, risco: true, marca: Marca::Ponto, pontos: Marcas::PorJanela, placa: true, onde: Onde::Esq, ..p.f.m };
    p.f.v[2].erguida = 0.14; p.f.v[2].dy = -30.0; p.f.v[2].dx = 20.0;
    p.f.ampliar(0.0, w, 0.0);
    peca::foto(&format!("{destino}\\dock-outra-{tom}.bmp"), &mut p, w, h, k, fundo)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn fila(n: usize, onde: Onde) -> Fila {
        let m = Medidas { tam: 0.8, amplia: 0.6, espaco: 14.0, grossura: 72.0, pontas: 69.0, folga: 6.0, raio: 0.0, alcance: 150.0, onde, risco: true, marca: Marca::Ponto, apaga: false, placa: false, pontos: Marcas::Uma };
        let mut f = Fila { v: (0..n).map(|i| Celula::nova(&format!("C:\\p{i}.exe"), &format!("p{i}"), Grupo::Fixo)).collect(), m, desliza: 0.0 };
        f.v.push(Celula::nova("C:\\aberto.exe", "aberto", Grupo::Aberto));
        f
    }
    #[test] fn o_mouse_continua_no_mesmo_icone() {
        for onde in [Onde::Meio, Onde::Esq, Onde::Dir] {
            let mut f = fila(8, onde);
            f.ampliar(0.0, 1920.0, 0.0);
            for i in 0..9 {
                f.ampliar(0.0, 1920.0, 0.0);
                let x = f.centros(1920.0)[i] * f.m.tam;
                assert_eq!(f.em(x, 1920.0), Some(i));
                f.ampliar(x, 1920.0, 1.0);
                // Num canto a borda fica parada e os icones andam: o que cair sob o mouse tem de ser o maior.
                let q = f.em(x, 1920.0).unwrap();
                assert!(f.v.iter().all(|c| c.zoom <= f.v[q].zoom + 0.001), "{onde:?} {i}");
                if onde == Onde::Meio { assert!(q == i && f.v[i].zoom > 1.59, "{q} {i}"); }
            }
        }
    }
    #[test] fn trocar_nao_da_pulo() {
        let mut f = fila(5, Onde::Meio);
        let antes = f.centros(1920.0);
        f.trocar(0, 2, 1920.0);
        assert_eq!(f.v.iter().take(3).map(|c| c.nome.as_str()).collect::<Vec<_>>(), ["p1", "p2", "p0"]);
        // Aos olhos, os vizinhos ainda estao onde estavam.
        let agora = f.centros(1920.0);
        assert!((agora[0] + f.v[0].dx - antes[1]).abs() < 0.01 && (agora[1] + f.v[1].dx - antes[2]).abs() < 0.01 && f.v[3].dx == 0.0);
        // Um aberto levado para os fixados fica fixo, e o risco some com ele.
        assert!(f.risca(5));
        f.trocar(5, 1, 1920.0);
        assert!(f.v[1].nome == "aberto" && f.v[1].grupo == Grupo::Fixo && f.riscos() == 0.0);
    }
    #[test] fn so_conta_o_que_chegou_depois() {
        let v = [("App!X", "Correio", 10), ("outro", "Correio", 20), ("outro", "Chat", 30)].map(|a| (a.0.to_string(), a.1.to_string(), a.2));
        assert_eq!([contar(&v, &["app!x".into()], "Nada", 0), contar(&v, &["c".into()], "correio", 0), contar(&v, &["c".into()], "correio", 15), contar(&v, &["c".into()], "Chat", 30)], [1, 2, 1, 0]);
    }
    #[test] fn quem_abre_e_quem_fecha() {
        let mut f = fila(2, Onde::Meio);
        assert!(f.receber(vec![("c:\\P1.EXE".into(), vec![7]), ("C:\\novo.exe".into(), vec![8, 9])], true));
        assert_eq!(f.v[1].janelas, [7]);
        assert_eq!(f.v.iter().filter(|c| c.grupo == Grupo::Aberto).map(|c| c.chave.as_str()).collect::<Vec<_>>(), ["C:\\novo.exe"]);
        assert!(!f.receber(vec![("C:\\novo.exe".into(), vec![9])], true));
        assert!(f.receber(vec![("C:\\novo.exe".into(), vec![9])], false) && f.v.len() == 2);
    }
}
