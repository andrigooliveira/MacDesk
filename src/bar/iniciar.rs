//! O menu iniciar e a busca: uma janela com um campo no topo, que some ao perder o foco.
//! Setas escolhem, Enter abre, Ctrl+Enter mostra o arquivo na pasta, digitar busca e Esc volta ou fecha.
use crate::idioma::tr;
use super::ajustes::{self, Fixo};
use super::busca::{self, Achado, App, Tipo};
use super::icones::{self, Icone};
use super::{CASA, desenhos, dock, programas};
use crate::files::campo::{Campo, Fez};
use crate::janela::Fazer;
use crate::menu::{Item, item, risco};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca, menu};
use crate::snap::tomada::{Monitor, alt, larg};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Campo, Fixo(usize), App(usize), Arquivo(usize), Achado(usize), Todos(bool), Limpar, Conta, Lado(usize) }
#[derive(Clone, PartialEq, Debug)]
enum Que { Titulo(String), Botao(&'static str, A), Azulejo(A), Linha(A) }
/// Um fixado sendo levado: qual, de onde o mouse saiu e onde ele estava.
struct Leva { i: usize, de: (f32, f32), casa: (f32, f32), vai: bool }
/// Quanto um fixado esta fora do lugar, e o tamanho dele.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Solto { x: f32, y: f32, z: f32 }
const PARADO: Solto = Solto { x: 0.0, y: 0.0, z: 1.0 };

/// As medidas escolhidas nos ajustes.
#[derive(Clone)]
struct Jeito { colunas: usize, altura: f32, icone: f32, espaco: f32, nomes: bool, letra: f32, canto: f32, lista: String, conta: bool, lados: Vec<usize> }
impl Jeito {
    fn ler() -> Jeito {
        let (n, s) = (ajustes::num, ajustes::sim);
        let lados = ["StartHome", "StartDocuments", "StartDownloads", "StartGear", "StartPower"].iter().enumerate().filter(|l| s(l.1)).map(|l| l.0).collect();
        Jeito { colunas: n("StartColumns").round() as usize, altura: n("StartHeight"), icone: n("StartIcon"), espaco: n("StartSpacing"), nomes: s("StartNames"), letra: n("StartText"), canto: n("StartCorner"), lista: ajustes::txt("StartList"), conta: s("StartAccount"), lados }
    }
    fn azulejo(&self) -> f32 { if self.nomes { 19.0 + self.icone + (self.letra * 2.75).ceil() } else { self.icone + 18.0 } }
}
/// Simbolo e nome de cada botao do rodape.
const LADOS: [(&str, &str); 5] = [("\u{E8B7}", "Pasta pessoal"), ("\u{E8A5}", "Documentos"), ("\u{E896}", "Downloads"), ("\u{E713}", "Configurações do Windows"), ("\u{E7E8}", "Energia")];
const LADO: f32 = 18.0; const LINHA: f32 = 47.0; const BUSCA: f32 = 640.0; const MAX: f32 = 470.0; const RISCO: f32 = 11.0; const RODAPE: f32 = 58.0;

struct Janela { /** O iniciar; senao, a busca. */ inicio: bool, q: Jeito, w: f32, corpo: f32, campo: Campo, aceso: bool, b: Botoes<A>, escolhido: Option<A>, rola: f32, todos: bool,
    fixos: Vec<Fixo>, soltos: Vec<Solto>, /** Primeira vez: ainda nao ha lista gravada. */ fresco: bool, apps: Arc<Vec<App>>, recentes: Vec<Achado>,
    achados: Vec<(&'static str, Achado, String)>, arquivos: Vec<Achado>, usados: Vec<Achado>, vez: u32, leva: Option<Leva>, menu: bool, conta: String, foto: Option<Arc<Icone>>, pede: Option<Sender<(String, Tipo)>>, px: u32, desde: Instant, quadro: Instant }

type Recado = (u32, Box<dyn FnOnce(&mut Janela, Jan)>);
/// Nada: ainda sendo lido. `Some(None)`: nao tem.
type Guardados = HashMap<String, Option<Option<Arc<Icone>>>>;
thread_local! { static ABERTA: Cell<Option<(Jan, bool, u32)>> = const { Cell::new(None) }; static RECADOS: RefCell<Vec<Recado>> = const { RefCell::new(vec![]) }; static VEZES: Cell<u32> = const { Cell::new(0) }; static FECHOU: Cell<Option<(Instant, bool)>> = const { Cell::new(None) }; static ICONES: RefCell<Guardados> = RefCell::default(); }
const RECADO: usize = 1; const ESPERA: usize = 2; const PISCA: usize = 3; const SURGE: usize = 4; const QUADRO: usize = 5;
fn com(de: u32, f: impl FnOnce(&mut Janela, Jan) + 'static) { if let Some((j, _, v)) = ABERTA.get() { if v == de && j.viva() { RECADOS.with_borrow_mut(|r| r.push((de, Box::new(f)))); j.avisar(RECADO); } } }
/// Os icones escolhidos mudaram.
pub fn esquecer_icones() { ICONES.with_borrow_mut(|v| v.clear()); }
/// O iniciar esta na tela?
pub fn aberto() -> bool { ABERTA.get().is_some_and(|a| a.1 && a.0.viva()) }
pub fn fechar() { if let Some((j, i, _)) = ABERTA.take() { FECHOU.set(Some((Instant::now(), i))); j.fechar(); } }
pub fn alternar(inicio: bool) {
    let havia = ABERTA.get().filter(|a| a.0.viva()).map(|a| a.1);
    fechar();
    if havia != Some(inicio) { abrir(inicio); }
}
/// Por um botao: apertar o mouse ja fechou a janela, e soltar nao deve abrir outra.
pub fn clicar(inicio: bool) {
    if inicio && !ajustes::sim("OwnStart") { return super::tecla_iniciar(); }
    if FECHOU.get().is_some_and(|f| f.1 == inicio && f.0.elapsed().as_millis() < 400) { return; }
    alternar(inicio);
}

fn novo(inicio: bool, m: &Monitor) -> Janela {
    let q = Jeito::ler();
    let (lm, am) = (larg(m.area) as f32 / m.k, alt(m.area) as f32 / m.k);
    let w = if inicio { (q.colunas as f32 * (q.icone + q.espaco)).clamp(380.0, (lm - 2.0 * LADO - 40.0).max(380.0)) + 2.0 * LADO } else { BUSCA };
    let px = (((q.icone.max(30.0) * m.k * 1.25 / 32.0).ceil() * 32.0) as u32).clamp(64, 256);
    let mut v = Janela { inicio, w, corpo: 0.0, campo: Campo::default(), aceso: true, b: Botoes::default(), escolhido: None, rola: 0.0, todos: ajustes::txt("StartPage") == "All", fixos: vec![], soltos: vec![], fresco: false, apps: busca::apps(), recentes: vec![], achados: vec![], arquivos: vec![], usados: vec![], vez: 0, leva: None, menu: false, conta: String::new(), foto: None, pede: None, px, desde: Instant::now(), quadro: Instant::now(), q };
    if inicio {
        // Entre a barra do topo e 12 acima da borda de baixo.
        v.corpo = (am - 52.0 - v.topo() - v.rodape() - 2.0).clamp(200.0, v.q.altura.max(200.0));
        let f = ajustes::fixos_de("inicio.json");
        v.fresco = f.is_none();
        v.fixos = f.unwrap_or_else(ajustes::fixos);
        v.soltos = vec![PARADO; v.fixos.len()];
        if v.fresco { completar(&mut v.fixos, &v.apps); v.soltos = vec![PARADO; v.fixos.len()]; }
    }
    v
}
/// Na primeira vez entram, alem dos da dock, alguns do Windows.
fn completar(f: &mut Vec<Fixo>, apps: &[App]) {
    for id in ["windows.immersivecontrolpanel_", "Microsoft.WindowsStore_", "Microsoft.Windows.Photos_", "Microsoft.WindowsCalculator_", "Microsoft.WindowsNotepad_", "Microsoft.Paint_", "Microsoft.ScreenSketch_", "Microsoft.WindowsAlarms_", "Microsoft.WindowsTerminal_", "Microsoft.WindowsCamera_"] {
        let Some(a) = apps.iter().find(|a| a.a.chave.get(..id.len()).is_some_and(|c| c.eq_ignore_ascii_case(id))) else { continue };
        if !f.iter().any(|x| mesmo(x, &a.a)) { f.push(Fixo { chave: a.a.chave.clone(), nome: a.a.nome.clone() }); }
    }
}
/// O mesmo programa pode vir pelo caminho, da dock, ou pelo identificador, da lista do Windows; o nome e igual.
fn mesmo(f: &Fixo, a: &Achado) -> bool { busca::certa(&f.chave).eq_ignore_ascii_case(&a.chave) || !f.nome.is_empty() && f.nome.to_lowercase() == a.nome.to_lowercase() }
/// O canto da janela, com a sombra, em pontos do monitor.
fn canto(v: &Janela, m: &Monitor, onde: &str) -> (f32, f32) {
    let (lm, am) = (larg(m.area) as f32 / m.k, alt(m.area) as f32 / m.k);
    if !v.inicio { return ((lm - v.w) / 2.0 - HALO, am * 0.2 - HALO); }
    let h = v.topo() + v.corpo + v.rodape() + 2.0;
    let chao = am - 12.0;
    let y = if onde == "Middle" { (am / 2.0 - h / 2.0).min(chao - h).max(40.0) } else { chao - h };
    let x = match onde { "Left" => 12.0, "Right" => lm - 12.0 - v.w, _ => (lm - v.w) / 2.0 };
    (x - HALO, y - HALO)
}
fn abrir(inicio: bool) {
    let Some(m) = dock::principal() else { return };
    super::painel::fechar();
    let mut v = novo(inicio, &m);
    let (x, y) = canto(&v, &m, &ajustes::txt("StartPlace"));
    let h = if inicio { v.topo() + v.corpo + v.rodape() + 2.0 } else { v.topo() + MAX } + HALO * 2.0;
    let p = |n: f32| (n * m.k).round() as i32;
    let (l, t) = (m.area.left + p(x), m.area.top + p(y));
    let onde = RECT { left: l, top: t, right: l + p(v.w + HALO * 2.0), bottom: t + p(h) };
    let (manda, r) = mpsc::channel::<(String, Tipo)>();
    v.pede = Some(manda);
    v.procurar();
    let surge = inicio && ajustes::txt("StartFade") != "None";
    let (px, quantos) = (v.px, if inicio && ajustes::sim("StartRecents") { ajustes::num("StartRecentCount") as usize } else { 0 });
    let Ok(j) = peca::abrir(Molde { titulo: if inicio { "MacBar Iniciar" } else { "MacBar Busca" }.into(), onde, k: m.k, foco: true, oculta: false, casa: CASA, ..Default::default() }, v) else { return };
    let n = VEZES.get() + 1; VEZES.set(n);
    ABERTA.set(Some((j, inicio, n)));
    // A lista da vez anterior ja serve enquanto a nova e lida.
    crate::casco::em_outra_linha(move || {
        if inicio { let (c, f) = conta(); super::entregar(Box::new(move || com(n, move |v, j| { v.conta = c; v.foto = f; j.redesenhar(); }))); }
        if quantos > 0 { let r = busca::abertos_ha_pouco(quantos); super::entregar(Box::new(move || com(n, move |v, j| { v.recentes = r; j.redesenhar(); }))); }
        let a = busca::ler_apps();
        super::entregar(Box::new(move || com(n, move |v, j| v.chegaram(a, j))));
    });
    crate::casco::em_outra_linha(move || for (c, t) in r {
        let i = if t == Tipo::App { icones::ler(&busca::certa(&c), &programas::nome(&c), px) } else { icones::de_arquivo(&c, &crate::obra::nome(&c), std::path::Path::new(&c).is_dir(), 64) };
        super::entregar(Box::new(move || { ICONES.with_borrow_mut(|v| v.insert(c, Some(i))); com(n, |_, j| j.redesenhar()); }));
    });
    if surge { j.forca(0.0); j.tempo(SURGE, 10); }
    j.tempo(PISCA, 530);
    j.pintar_ja();
    j.mostrar(true);
}
/// O numero da conta no Windows.
pub fn sid() -> Option<String> {
    use windows::Win32::Security::{Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let (mut b, mut n) = ([0u64; 32], 0);
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as *mut _), 256, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        let mut p = windows::core::PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut p).ok()?;
        let s = p.to_string().ok();
        LocalFree(Some(HLOCAL(p.0 as *mut _)));
        s
    }
}
/// O nome e a foto da conta, que o proprio Windows guarda.
fn conta() -> (String, Option<Arc<Icone>>) {
    windows_core::link!("secur32.dll" "system" fn GetUserNameExW(formato: i32, nome: *mut u16, n: *mut u32) -> u8);
    let (mut b, mut n) = ([0u16; 256], 256u32);
    let nome = if unsafe { GetUserNameExW(3, b.as_mut_ptr(), &mut n) } != 0 { crate::ajustes::de_largo(&b) } else { String::new() };
    let nome = if nome.trim().is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { nome };
    let foto = sid().and_then(|s| crate::info::do_registro(&format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AccountPicture\\Users\\{s}"), "Image96")).and_then(|a| std::fs::read(a).ok()).and_then(|b| icones::da_imagem(&b, 96));
    (nome, foto)
}

impl Janela {
    fn texto(&self) -> String { self.campo.texto().trim().to_string() }
    fn buscando(&self) -> bool { !self.inicio || !self.texto().is_empty() }
    fn topo(&self) -> f32 { if self.inicio { 52.0 + RISCO } else { 56.0 + 9.0 } }
    fn rodape(&self) -> f32 { if self.q.conta || !self.q.lados.is_empty() { RODAPE } else { 10.0 } }
    fn achado(&self, a: A) -> Option<Achado> {
        match a {
            A::Fixo(i) => self.fixos.get(i).map(|f| { let c = busca::certa(&f.chave); Achado { tipo: Tipo::App, nome: if f.nome.is_empty() || programas::e_explorer(&c) { programas::nome(&c) } else { f.nome.clone() }, chave: c, detalhe: tr("Aplicativo").into() } }),
            A::App(i) => self.apps.get(i).map(|a| a.a.clone()), A::Arquivo(i) => self.recentes.get(i).cloned(), A::Achado(i) => self.achados.get(i).map(|a| a.1.clone()), _ => None,
        }
    }
    /// O que vai no corpo, contando do canto dele, e a altura de tudo.
    fn arranjo(&self) -> (Vec<(Area, Que)>, f32) {
        let (mut v, mut y, w, q) = (vec![], 0.0, self.w, &self.q);
        let l = w - 2.0 * LADO;
        if self.buscando() {
            let mut g = "";
            for (i, a) in self.achados.iter().enumerate() {
                if a.0 != g {
                    if i > 0 { y += 8.0; }
                    g = a.0;
                    if g == "Recentes" { y += 2.0; }
                    v.push((area(LADO, y, 300.0, 18.0), Que::Titulo(tr(g).into())));
                    if g == "Recentes" { v.push((area(w - 14.0 - 66.0, y - 2.0, 66.0, 23.0), Que::Botao(tr("Limpar"), A::Limpar))); y += 5.0; }
                    y += 20.0;
                }
                v.push((area(8.0, y, w - 16.0, LINHA), Que::Linha(A::Achado(i)))); y += LINHA;
            }
            return (v, if self.achados.is_empty() { 0.0 } else { y + 8.0 });
        }
        let topo = |v: &mut Vec<(Area, Que)>, t: &str, b: &'static str, a, l2| { v.push((area(LADO + 6.0, 0.0, 300.0, 23.0), Que::Titulo(t.into()))); v.push((area(w - LADO - l2, 0.0, l2, 23.0), Que::Botao(b, a))); };
        let grade = |v: &mut Vec<(Area, Que)>, y: &mut f32, n: Vec<A>, colunas: usize, h: f32, linha: bool| {
            let c = l / colunas as f32;
            for (i, a) in n.iter().enumerate() { let r = area(LADO + (i % colunas) as f32 * c, *y + (i / colunas) as f32 * h, c, h); v.push((r, if linha { Que::Linha(*a) } else { Que::Azulejo(*a) })); }
            *y += n.len().div_ceil(colunas) as f32 * h;
        };
        if self.todos {
            topo(&mut v, tr("Todos os aplicativos"), tr("Voltar aos fixados"), A::Todos(false), 132.0);
            y = 29.0;
            let (linhas, letras) = (q.lista == "Rows", q.lista == "Letters");
            let n: Vec<(usize, char)> = self.apps.iter().enumerate().filter(|a| !a.1.desinstala()).map(|(i, a)| (i, if letras { busca::letra(&a.a.nome) } else { ' ' })).collect();
            for (i, g) in n.chunk_by(|a, b| a.1 == b.1).enumerate() {
                if letras { if i > 0 { y += 12.0; } v.push((area(LADO + 6.0, y, 200.0, 18.0), Que::Titulo(g[0].1.to_string()))); y += 21.0; }
                grade(&mut v, &mut y, g.iter().map(|a| A::App(a.0)).collect(), if !linhas { q.colunas } else if w > 640.0 { 3 } else { 2 }, if linhas { 44.0 } else { q.azulejo() }, linhas);
            }
        } else {
            topo(&mut v, tr("Fixados"), tr("Todos os aplicativos"), A::Todos(true), 144.0);
            y = 29.0;
            grade(&mut v, &mut y, (0..self.fixos.len()).map(A::Fixo).collect(), q.colunas, q.azulejo(), false);
            if !self.recentes.is_empty() { y += 10.0; v.push((area(LADO + 6.0, y, 300.0, 18.0), Que::Titulo(tr("Arquivos recentes").into()))); y += 21.0; grade(&mut v, &mut y, (0..self.recentes.len()).map(A::Arquivo).collect(), 2, LINHA, true); }
        }
        (v, y + 6.0)
    }
    fn visivel(&self, alto: f32) -> f32 { if self.inicio { self.corpo } else { alto.min(MAX) } }
    fn da_grade(&self, i: usize) -> (f32, f32) { let n = self.q.colunas; ((i % n) as f32 * (self.w - 2.0 * LADO) / n as f32, (i / n) as f32 * self.q.azulejo()) }

    // ---- A procura ----

    /// Refaz a lista. Os arquivos da busca anterior ficam ate chegarem os novos, para nada pular.
    fn listar(&mut self) {
        let t = self.texto();
        let antes = self.escolhido.and_then(|a| if let A::Achado(i) = a { self.achados.get(i).filter(|_| i > 0).map(|a| a.1.clone()) } else { None });
        let nada = String::new;
        self.achados = if t.is_empty() { if self.inicio { vec![] } else { busca::lembrados().into_iter().map(|(a, q)| ("Recentes", a, q)).collect() } } else {
            let mut v: Vec<_> = busca::rapidos(&t, &self.apps, &self.usados).into_iter().map(|(g, a)| (g, a, nada())).collect();
            v.extend(self.arquivos.iter().map(|a| ("Arquivos", a.clone(), nada())));
            v.push(("Web", busca::na_web(&t), nada()));
            v
        };
        self.escolhido = if self.buscando() && !self.achados.is_empty() { Some(A::Achado(antes.and_then(|a| self.achados.iter().position(|x| x.1 == a)).unwrap_or(0))) } else { None };
    }
    fn procurar(&mut self) {
        self.vez += 1;
        if self.texto().is_empty() { self.arquivos.clear(); }
        if self.usados.is_empty() { self.usados = busca::lembrados().into_iter().map(|a| a.0).collect(); }
        self.rola = 0.0; self.escolhido = None;
        self.listar();
    }
    fn mudou(&mut self, j: Jan) { self.procurar(); if self.texto().is_empty() { j.parar(ESPERA); } else { j.tempo(ESPERA, 120); } j.redesenhar(); }
    fn chegaram(&mut self, a: Arc<Vec<App>>, j: Jan) {
        self.apps = a;
        if std::mem::take(&mut self.fresco) && !self.apps.is_empty() { completar(&mut self.fixos, &self.apps); self.soltos.resize(self.fixos.len(), PARADO); self.guardar(); }
        if self.buscando() { self.listar(); }
        j.redesenhar();
    }
    fn guardar(&self) { ajustes::por_fixos_em("inicio.json", &self.fixos); }

    // ---- Escolher e abrir ----

    fn abrir(&mut self, a: A, pasta: bool, j: Jan) {
        match a {
            A::Todos(s) => { self.todos = s; self.rola = 0.0; self.escolhido = None; j.redesenhar(); }
            A::Limpar => { busca::esquecer(); self.usados.clear(); self.listar(); j.redesenhar(); }
            A::Conta => sair(|| crate::casco::abrir("ms-settings:yourinfo")),
            A::Lado(4) => self.energia(j),
            A::Lado(n) => sair(move || { use windows::Win32::UI::Shell::*; match n { 3 => crate::casco::abrir("ms-settings:"), n => if let Some(c) = crate::casco::pasta_conhecida([&FOLDERID_Profile, &FOLDERID_Documents, &FOLDERID_Downloads][n]) { crate::casa::pasta(&c); } } }),
            A::Campo => {}
            a => if let Some(x) = self.achado(a) { let da_busca = matches!(a, A::Achado(_)); sair(move || if pasta && x.tipo == Tipo::Arquivo { crate::casa::pasta(&x.chave) } else { busca::abrir(&x, da_busca) }); },
        }
    }
    /// O mais perto na direcao da seta. Para os lados segue a ordem, passando de uma linha para a outra.
    fn passo(&self, k: VIRTUAL_KEY) -> Option<A> {
        let v: Vec<(Area, A)> = self.arranjo().0.into_iter().filter_map(|(r, q)| match q { Que::Azulejo(a) | Que::Linha(a) => Some((r, a)), _ => None }).collect();
        let Some(i) = self.escolhido.and_then(|e| v.iter().position(|x| x.1 == e)) else { return v.first().map(|x| x.1) };
        let n = match k {
            VK_LEFT => i.saturating_sub(1), VK_RIGHT => (i + 1).min(v.len() - 1),
            _ => { let (a, s) = (v[i].0, if k == VK_DOWN { 1.0 } else { -1.0 }); let longe = |r: &Area| (((r.y - a.y) * s).round(), (r.x + r.w / 2.0 - a.x - a.w / 2.0).abs()); (0..v.len()).filter(|n| (v[*n].0.y - a.y) * s > 1.0).min_by(|x, y| { let (x, y) = (longe(&v[*x].0), longe(&v[*y].0)); x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)) }).unwrap_or(i) }
        };
        Some(v[n].1)
    }
    fn andar(&mut self, k: VIRTUAL_KEY, j: Jan) {
        self.escolhido = self.passo(k);
        let (v, alto) = self.arranjo();
        let ve = self.visivel(alto);
        if let Some((r, _)) = self.escolhido.and_then(|e| v.iter().find(|x| x.1 == Que::Azulejo(e) || x.1 == Que::Linha(e))) {
            // Na primeira linha, o titulo tambem aparece.
            let primeira = v.iter().filter(|x| matches!(x.1, Que::Azulejo(_) | Que::Linha(_))).all(|x| x.0.y >= r.y - 1.0);
            self.rola = if primeira { 0.0 } else { self.rola.max(r.y + r.h - ve).min(r.y) }.clamp(0.0, (alto - ve).max(0.0));
        }
        j.redesenhar();
    }
    fn tecla(&mut self, k: VIRTUAL_KEY, j: Jan) {
        let (ctrl, shift, _) = peca::teclas();
        let vazio = self.campo.vazio();
        match k {
            VK_ESCAPE if !vazio => { self.campo.por(""); self.mudou(j); }
            VK_ESCAPE if self.inicio && self.todos && ajustes::txt("StartPage") != "All" => self.abrir(A::Todos(false), false, j),
            VK_ESCAPE => peca::adiar(fechar),
            VK_RETURN => if let Some(a) = self.escolhido { self.abrir(a, ctrl, j); },
            VK_UP | VK_DOWN => self.andar(k, j),
            VK_LEFT | VK_RIGHT if vazio && self.inicio => self.andar(k, j),
            VK_TAB => if self.inicio && !self.buscando() { self.abrir(A::Todos(!self.todos), false, j); },
            VK_APPS => if let Some(a) = self.escolhido { self.opcoes(a, j); },
            k => { self.aceso = true; match self.campo.tecla(k, ctrl, shift) { Fez::Mudou => self.mudou(j), Fez::Nada => {} _ => j.redesenhar() } }
        }
    }

    // ---- Menus ----

    fn com_menu(&mut self, v: impl FnOnce() -> Vec<Item> + 'static, f: impl FnOnce(&mut Janela, Jan, usize) + 'static) {
        if std::mem::replace(&mut self.menu, true) { return; }
        let de = VEZES.get();
        peca::adiar(move || { let r = menu(v()); com(de, move |p, j| { p.menu = false; peca::adiar(move || if j.viva() { j.mostrar(true); }); if let Some(n) = r { f(p, j, n); } j.redesenhar(); }); });
    }
    fn energia(&mut self, _: Jan) {
        let l = |d, t: &str, n| item(desenhos::de(d), t, false, Fazer::Escolha(n));
        self.com_menu(move || vec![Item { ponta: "Win+L".into(), ..l("lock", tr("Bloquear Tela"), 0) }, l("moon", tr("Repouso"), 1), risco(), l("restart", tr("Reiniciar…"), 2), l("power", tr("Desligar…"), 3), risco(), l("signout", tr("Finalizar Sessão…"), 4)], |_, _, n| sair(move || super::topo::energia(n)));
    }
    fn opcoes(&mut self, a: A, _: Jan) {
        let Some(x) = self.achado(a) else { return };
        if matches!(x.tipo, Tipo::Conta | Tipo::Timer | Tipo::Web) { return; }
        let (da_busca, app) = (matches!(a, A::Achado(_)), x.tipo == Tipo::App);
        // Na busca, os fixados do iniciar vem do arquivo.
        let fixos = if self.inicio { self.fixos.clone() } else { ajustes::fixos_de("inicio.json").unwrap_or_else(ajustes::fixos) };
        let preso = fixos.iter().any(|f| mesmo(f, &x));
        let exe = std::rc::Rc::new(RefCell::new(None::<String>));
        let (e2, y) = (exe.clone(), x.clone());
        self.com_menu(move || {
            let l = |d, t: &str, n| item(desenhos::de(d), t, false, Fazer::Escolha(n));
            let mut v = vec![l("open", tr("Abrir"), 0)];
            if y.tipo == Tipo::Arquivo { v.push(l("picture", tr("Abrir Local do Arquivo"), 1)); }
            if app {
                let e = busca::alvo(&y.chave);
                if e.as_ref().is_some_and(|e| [".exe", ".msc", ".bat", ".cmd"].iter().any(|x| e.to_lowercase().ends_with(x))) { v.push(l("unlock", tr("Abrir como Administrador"), 2)); }
                v.push(risco());
                v.push(if preso { l("unpin", tr("Desafixar do Iniciar"), 3) } else { l("pin", tr("Fixar no Iniciar"), 3) });
                let c = e.clone().unwrap_or(y.chave.clone());
                if !ajustes::fixos().iter().any(|f| f.chave.eq_ignore_ascii_case(&c) || mesmo(f, &y)) { v.push(l("dock", tr("Manter no Dock"), 4)); }
                if !y.chave.starts_with("macdesk:") && !programas::e_explorer(&y.chave) { v.push(risco()); if e.is_some() { v.push(l("picture", tr("Abrir Local do Arquivo"), 1)); } v.push(l("trash", tr("Desinstalar…"), 5)); }
                *e2.borrow_mut() = e;
            }
            v
        }, move |p, _, n| {
            let e = exe.borrow().clone();
            match n {
                0 => sair(move || busca::abrir(&x, da_busca)),
                1 => { let c = e.unwrap_or(x.chave); sair(move || crate::casa::pasta(&c)); }
                // Um atalho com argumentos, como o prompt do Visual Studio, precisa deles.
                2 => if let Some(e) = e { let args = if x.chave.contains(":\\") { String::new() } else { let (a, r) = programas::ligacao(&format!("shell:AppsFolder\\{}", x.chave)); if a.eq_ignore_ascii_case(&e) { r } else { String::new() } }; sair(move || crate::casco::em_outra_linha(move || { crate::task::acoes::executar(&e, &args, true); })); },
                3 => { let mut f = fixos; if preso { f.retain(|f| !mesmo(f, &x)); } else { f.push(Fixo { chave: x.chave, nome: x.nome }); } if p.inicio { p.trocar_fixos(f); p.guardar(); } else { ajustes::por_fixos_em("inicio.json", &f); } }
                4 => dock::fixar(e.unwrap_or(x.chave), x.nome),
                _ => sair(|| crate::casco::abrir("ms-settings:appsfeatures")),
            }
        });
    }

    // ---- Trocar os fixados de lugar ----

    /// Quem ja estava desliza ate o lugar novo; quem entrou cresce nele.
    fn trocar_fixos(&mut self, novos: Vec<Fixo>) {
        self.soltos = novos.iter().enumerate().map(|(n, f)| match self.fixos.iter().position(|x| x == f) { Some(i) => { let (a, b, s) = (self.da_grade(i), self.da_grade(n), self.soltos[i]); Solto { x: s.x + a.0 - b.0, y: s.y + a.1 - b.1, z: s.z } } None => Solto { z: 0.6, ..PARADO } }).collect();
        self.fixos = novos;
        self.quadro = Instant::now();
        if let Some((j, ..)) = ABERTA.get() { j.tempo(QUADRO, 10); }
    }
    /// `x` e `y` na medida do corpo, ja com a rolagem.
    fn levar(&mut self, x: f32, y: f32, j: Jan) {
        let Some(l) = &mut self.leva else { return };
        if !l.vai { if (x - l.de.0).hypot(y - l.de.1) < 8.0 { return; } l.vai = true; self.quadro = Instant::now(); j.tempo(QUADRO, 10); }
        let (i, casa, de) = (l.i, l.casa, l.de);
        let (n, c, h) = (self.q.colunas, (self.w - 2.0 * LADO) / self.q.colunas as f32, self.q.azulejo());
        let coluna = (((x - LADO) / c).max(0.0) as usize).min(n - 1);
        let para = ((((y - 29.0) / h).max(0.0)) as usize * n + coluna).min(self.fixos.len() - 1);
        let mut em = i;
        while em != para {
            let v = if para > em { em + 1 } else { em - 1 };
            let (a, b) = (self.da_grade(v), self.da_grade(em));
            self.fixos.swap(em, v); self.soltos.swap(em, v);
            self.soltos[em].x += a.0 - b.0; self.soltos[em].y += a.1 - b.1;
            em = v;
        }
        // Ele segue a mao, sem sair da grade.
        let (s, linhas) = (self.da_grade(em), self.fixos.len().div_ceil(n) as f32);
        let (px, py) = ((casa.0 + x - de.0).clamp(-10.0, self.w - 2.0 * LADO - c + 10.0), (casa.1 + y - de.1).clamp(-10.0, (linhas - 1.0) * h + 10.0));
        self.soltos[em].x = px - s.0; self.soltos[em].y = py - s.1;
        if let Some(l) = &mut self.leva { l.i = em; }
        self.escolhido = Some(A::Fixo(em));
        j.redesenhar();
    }
    fn mexer(&mut self, dt: f32) -> bool {
        let f = (-dt / 0.07).exp();
        let preso = self.leva.as_ref().filter(|l| l.vai).map(|l| l.i);
        let mut mexe = false;
        for (i, s) in self.soltos.iter_mut().enumerate() {
            let z = if preso == Some(i) { 1.1 } else { s.x *= f; s.y *= f; 1.0 };
            s.z = z + (s.z - z) * f;
            if preso != Some(i) && s.x.abs() < 0.3 && s.y.abs() < 0.3 && (s.z - 1.0).abs() < 0.004 { *s = PARADO; } else { mexe = true; }
        }
        mexe
    }

    // ---- O desenho ----

    fn icone(&self, d: &Tela, x: &Achado, a: Area, c: Tinta) {
        let s = match x.tipo { Tipo::Conta => "\u{E8EF}", Tipo::Timer => "\u{E916}", Tipo::Ajuste => "\u{E713}", Tipo::Web => "\u{E774}", _ => "" };
        if !s.is_empty() { return d.simbolo(s, a, 20.0, c); }
        let i = ICONES.with_borrow(|v| v.get(&x.chave).cloned());
        match i {
            Some(Some(Some(i))) => icones::por(d, &i, a, 1.0), Some(None) => {}
            // O programa saiu do computador, ou o arquivo nao tem icone.
            Some(Some(None)) => d.simbolo(if x.tipo == Tipo::App { "\u{ECAA}" } else { "\u{E8A5}" }, a, a.h * 0.62, Tinta { a: c.a * 0.6, ..c }),
            None => { ICONES.with_borrow_mut(|v| v.insert(x.chave.clone(), None)); if let Some(p) = &self.pede { let _ = p.send((x.chave.clone(), x.tipo)); } }
        }
    }
    fn linha(&self, d: &Tela, t: &Tema, r: Area, a: A, sim: bool) {
        let Some(mut x) = self.achado(a) else { return };
        if matches!(a, A::App(_)) { x.detalhe.clear(); }
        let branco = tinta(0xFFFFFFFF);
        let (forte, fraco) = if sim { d.cheio(r, 8.0, t.destaque); (branco, branco) } else { (t.texto, t.fraco) };
        self.icone(d, &x, area(r.x + 11.0, r.y + (r.h - 30.0) / 2.0, 30.0, 30.0), forte);
        let lado = if let A::Achado(i) = a { self.achados[i].2.as_str() } else { "" };
        let l = if lado.is_empty() { 0.0 } else { let l = d.medida(lado, 11.5, false).ceil() + 2.0; d.texto(lado, area(r.x + r.w - 12.0 - l, r.y, l, r.h), 11.5, false, Lado::Dir, fraco); l + 12.0 };
        let (x0, w) = (r.x + 54.0, r.w - 66.0 - l);
        if x.detalhe.is_empty() { d.texto(&x.nome, area(x0, r.y, w, r.h), 14.0, false, Lado::Esq, forte); } else { d.texto(&x.nome, area(x0, r.y + 5.0, w, 20.0), 14.0, false, Lado::Esq, forte); d.texto(&x.detalhe, area(x0, r.y + 25.0, w, 16.0), 11.5, false, Lado::Esq, fraco); }
    }
    fn azulejo(&self, d: &Tela, t: &Tema, r: Area, a: A, sim: bool) {
        let Some(x) = self.achado(a) else { return };
        if sim { d.cheio(r, 12.0, t.sobre); }
        let i = self.q.icone;
        self.icone(d, &x, area(r.x + (r.w - i) / 2.0, r.y + 9.0, i, i), t.texto);
        if self.q.nomes { let l = (self.q.letra * 1.375).ceil(); for (n, s) in d.quebrar(&x.nome, r.w - 8.0, self.q.letra).iter().enumerate() { d.texto(s, area(r.x + 4.0, r.y + 15.0 + i + n as f32 * l, r.w - 8.0, l), self.q.letra, false, Lado::Meio, t.texto); } }
    }
    /// A cor de fundo e o tema que da leitura sobre ela.
    fn cores(&self) -> (Tinta, Tema, bool) {
        let mut claro = ajustes::claro();
        let propria = if self.inicio { ajustes::cor("StartColor") } else { None };
        if let Some(c) = propria { let p = |n: u32| (c >> n & 255) as f32; claro = (0.299 * p(16) + 0.587 * p(8) + 0.114 * p(0)) / 255.0 > 0.6; }
        let c = propria.unwrap_or(if claro { 0xEBEBEE } else { 0x252527 });
        (ajustes::com_forca(c, if self.inicio { ajustes::num("StartOpacity") } else { 0.97 }), tema(claro), claro)
    }
}
/// Fecha e, ja sem a janela, faz.
fn sair(f: impl FnOnce() + 'static) { peca::adiar(move || { fechar(); f(); }); }

impl Peca for Janela {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        if d.imagens.borrow().len() > 400 { d.imagens.borrow_mut().clear(); }
        let (fundo, t, claro) = self.cores();
        let (v, alto) = self.arranjo();
        let ve = self.visivel(alto);
        self.rola = self.rola.clamp(0.0, (alto - ve).max(0.0));
        let campo = self.topo() - if self.inicio { RISCO } else { 9.0 };
        let c = area(HALO, HALO, self.w, if self.inicio { self.topo() + ve + self.rodape() + 2.0 } else if ve > 0.0 { self.topo() + ve } else { campo });
        super::fundo_de(d, c, if self.inicio { self.q.canto } else { 18.0 }, fundo, if self.inicio { super::vidro::Papel::Inicio } else { super::vidro::Papel::Busca });
        let mut b = vec![];
        // O campo.
        let tam = if self.inicio { 17.0 } else { 22.0 };
        d.simbolo("\u{E721}", area(c.x + 18.0, c.y, tam, campo), tam - 1.0, t.fraco);
        let q = area(c.x + 30.0 + tam, c.y + 6.0, c.w - 48.0 - tam, campo - 12.0);
        if self.campo.vazio() { d.texto(if self.inicio { tr("Buscar apps, arquivos e ajustes") } else { tr("Busca") }, area(q.x + 3.0, q.y, q.w, q.h), tam, false, Lado::Esq, t.fraco); }
        self.campo.pintar(d, &t, q, tam, true, self.aceso, false);
        b.push((area(c.x, c.y, c.w, campo), A::Campo, ""));
        if ve > 0.0 { d.linha(c.x + LADO, c.y + campo, c.w - 2.0 * LADO, tinta(if claro { 0x22000000 } else { 0x30FFFFFF })); }
        // O corpo.
        let corpo = area(c.x, c.y + self.topo(), c.w, ve);
        let preso = self.leva.as_ref().filter(|l| l.vai).map(|l| A::Fixo(l.i));
        let redondo = tinta(if claro { 0x1C000000 } else { 0x30FFFFFF });
        d.cortar(corpo, || {
            let mut ultimo = None;
            for (r, q) in &v {
                let r = area(corpo.x + r.x, corpo.y + r.y - self.rola, r.w, r.h);
                let mexido = if let Que::Azulejo(A::Fixo(i)) = q { self.soltos[*i] != PARADO } else { false };
                if !r.cruza(corpo) && !mexido { continue; }
                let (ini, fim) = (r.y.max(corpo.y), (r.y + r.h).min(corpo.y + corpo.h));
                let toque = area(r.x, ini, r.w, (fim - ini).max(0.0));
                match q {
                    Que::Titulo(s) => d.texto(s, r, 12.0, true, Lado::Esq, t.fraco),
                    Que::Botao(s, a) => { d.cheio(r, 11.0, Tinta { a: redondo.a * if self.b.sobre == Some(*a) { 1.5 } else { 1.0 }, ..redondo }); d.texto(s, r, 12.0, false, Lado::Meio, t.texto); b.push((toque, *a, "")); }
                    Que::Linha(a) => { self.linha(d, &t, r, *a, self.escolhido == Some(*a)); b.push((toque, *a, "")); }
                    Que::Azulejo(a) => { if preso == Some(*a) { ultimo = Some((r, *a)); } else { self.solto(d, &t, r, *a); } b.push((toque, *a, "")); }
                }
            }
            // O que segue a mao passa por cima dos outros.
            if let Some((r, a)) = ultimo { self.solto(d, &t, r, a); }
        });
        if alto > ve && ve > 0.0 { let q = ve / alto; d.cheio(area(c.x + c.w - 8.0, corpo.y + self.rola * q, 4.0, ve * q), 2.0, t.trilho); }
        // O rodape.
        if self.inicio && self.rodape() == RODAPE {
            let y = corpo.y + ve;
            if self.q.conta {
                let r = area(c.x + 12.0, y + 9.0, 48.0 + d.medida(&self.conta, 13.0, false).min(c.w * 0.5).ceil() + 14.0, 40.0);
                if self.b.sobre == Some(A::Conta) { d.cheio(r, 8.0, t.sobre); }
                let f = area(r.x + 6.0, r.y + 5.0, 30.0, 30.0);
                match &self.foto { Some(i) => icones::redondo(d, i, f, 15.0), None => { d.bola(f.x + 15.0, f.y + 15.0, 15.0, redondo); d.simbolo("\u{E77B}", f, 14.0, t.texto); } }
                d.texto(&self.conta, area(r.x + 46.0, r.y, r.w - 50.0, r.h), 13.0, false, Lado::Esq, t.texto);
                b.push((r, A::Conta, tr("Sua conta")));
            }
            let mut x = c.x + c.w - 14.0;
            for n in self.q.lados.iter().rev() {
                x -= 34.0;
                let r = area(x, y + 12.0, 34.0, 34.0);
                if self.b.sobre == Some(A::Lado(*n)) { d.bola(x + 17.0, y + 29.0, 17.0, t.sobre); }
                d.simbolo(LADOS[*n].0, r, 15.3, t.texto);
                b.push((r, A::Lado(*n), tr(LADOS[*n].1)));
                x -= 4.0;
            }
        }
        self.b.v = b;
    }
    fn cursor(&self) -> windows::core::PCWSTR { if self.b.sobre == Some(A::Campo) { IDC_IBEAM } else { IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> {
        if self.leva.as_ref().is_some_and(|l| l.vai) || self.menu { return None; }
        match self.b.sobre { Some(a @ (A::Fixo(_) | A::App(_))) if self.q.lista != "Rows" || !self.todos => { let x = self.achado(a)?; (!self.q.nomes || x.nome.chars().count() > 22).then(|| Some((x.nome, self.b.onde(a)?))).flatten() } _ => self.b.dica() }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        let dentro = |s: &Janela, x: f32, y: f32| (x - HALO, y - HALO - s.topo() + s.rola);
        match e {
            E::Move(x, y) => {
                if self.leva.is_some() { let (x, y) = dentro(self, x, y); self.levar(x, y, j); if self.leva.as_ref().is_some_and(|l| l.vai) { return true; } }
                if self.campo.puxar(x) { j.redesenhar(); }
                if self.b.mover(x, y) {
                    // So ao mexer: a lista pode surgir embaixo do mouse. Na busca, sempre ha um escolhido.
                    match self.b.sobre { Some(a @ (A::Fixo(_) | A::App(_) | A::Arquivo(_) | A::Achado(_))) => self.escolhido = Some(a), _ => if !self.buscando() { self.escolhido = None; } }
                    j.redesenhar();
                }
            }
            E::Saiu => { if !self.buscando() { self.escolhido = None; } self.b.sair(); j.redesenhar(); }
            E::Desce(x, y, duas) => match self.b.descer(x, y) {
                Some(A::Campo) => { self.campo.apertar(x, duas, peca::teclas().1); self.aceso = true; j.redesenhar(); }
                Some(A::Fixo(i)) => { let (s, c) = (self.da_grade(i), self.soltos[i]); self.leva = Some(Leva { i, de: dentro(self, x, y), casa: (s.0 + c.x, s.1 + c.y), vai: false }); }
                _ => {}
            },
            E::Sobe(x, y) => {
                self.campo.soltar();
                if self.leva.take().is_some_and(|l| l.vai) { self.b.preso = None; self.guardar(); return true; }
                if let Some(a) = self.b.subir(x, y) { self.abrir(a, false, j); }
            }
            E::Direito(x, y) => if let Some(a) = self.b.em(x, y) { self.escolhido = Some(a).filter(|a| self.achado(*a).is_some()).or(self.escolhido); self.opcoes(a, j); j.redesenhar(); },
            E::Roda(n, ..) => { let (_, alto) = self.arranjo(); self.rola = (self.rola - n * 72.0).clamp(0.0, (alto - self.visivel(alto)).max(0.0)); j.redesenhar(); }
            E::Tecla(k) => self.tecla(k, j),
            E::Letra(c) => { self.aceso = true; if self.campo.letra(c) == Fez::Mudou { self.mudou(j); } }
            E::Tempo(RECADO) => { let n = ABERTA.get().map_or(0, |a| a.2); for (de, f) in RECADOS.take() { if de == n { f(self, j); } } }
            E::Tempo(ESPERA) => {
                j.parar(ESPERA);
                let (t, vez, de) = (self.texto(), self.vez, VEZES.get());
                crate::casco::em_outra_linha(move || { let v = busca::arquivos(&t); super::entregar(Box::new(move || com(de, move |p, j| if p.vez == vez { p.arquivos = v; p.listar(); j.redesenhar(); }))); });
            }
            E::Tempo(PISCA) => { self.aceso = !self.aceso; j.redesenhar(); }
            E::Tempo(SURGE) => { let f = self.desde.elapsed().as_secs_f32() / if ajustes::txt("StartFade") == "Soft" { 0.26 } else { 0.11 }; j.forca(f); if f >= 1.0 { j.parar(SURGE); } }
            E::Tempo(QUADRO) => { let dt = self.quadro.elapsed().as_secs_f32().min(0.1); self.quadro = Instant::now(); if !self.mexer(dt) { j.parar(QUADRO); } j.redesenhar(); }
            // Um menu nosso tambem tira o foco.
            E::Foco(false) => if !self.menu { peca::adiar(fechar); },
            E::Tema => j.redesenhar(),
            E::Cru(WM_DESTROY, ..) => { RECADOS.set(vec![]); ICONES.with_borrow_mut(|v| v.retain(|c, i| i.as_ref().is_some_and(|i| i.is_some()) && self.fixos.iter().any(|f| busca::certa(&f.chave) == *c))); }
            _ => return false,
        }
        true
    }
}
impl Janela {
    fn solto(&self, d: &Tela, t: &Tema, r: Area, a: A) {
        let s = if let A::Fixo(i) = a { self.soltos[i] } else { PARADO };
        let sim = self.escolhido == Some(a);
        if s == PARADO { return self.azulejo(d, t, r, a, sim); }
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        d.em(cx * (1.0 - s.z) + s.x, cy * (1.0 - s.z) + s.y, s.z, || self.azulejo(d, t, r, a, sim));
    }
}

/// Com os programas e os icones daqui. Os arquivos e a conta sao inventados.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let mon = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, livre: RECT::default(), k: 1.0 };
    busca::ler_apps();
    let arq = |n: &str| busca::arquivo(&format!("C:\\Trabalho\\{n}"));
    let tirar = |nome: &str, inicio: bool, f: &dyn Fn(&mut Janela)| {
        let mut v = novo(inicio, &mon);
        v.conta = "Uma pessoa".into();
        v.recentes = if inicio { ["Relatório de vendas.xlsx", "Contrato.docx", "Foto da viagem.jpg", "Apresentação de um projeto de nome bem comprido.pptx"].map(arq).to_vec() } else { vec![] };
        v.usados = vec![arq("x")];
        f(&mut v);
        let (w, h) = (v.w + HALO * 2.0, HALO * 2.0 + if inicio { v.topo() + v.corpo + v.rodape() + 2.0 } else { v.topo() + v.arranjo().1.min(MAX) });
        // Aqui os icones sao lidos na hora: a primeira passada so diz quais faltam.
        let (manda, r) = mpsc::channel::<(String, Tipo)>();
        v.pede = Some(manda);
        let (arquivo, fundo) = (format!("{destino}\\{nome}-{tom}.bmp"), if tom == "claro" { 0xFFBCD3E8 } else { 0xFF27405A });
        peca::foto(&arquivo, &mut v, w, h, k, fundo)?;
        for (c, t) in r.try_iter() { let i = if t == Tipo::App { icones::ler(&c, &programas::nome(&c), v.px) } else { None }; ICONES.with_borrow_mut(|v| v.insert(c, Some(i))); }
        peca::foto(&arquivo, &mut v, w, h, k, fundo)
    };
    tirar("inicio-fixados", true, &|v| v.escolhido = Some(A::Fixo(2)))?;
    tirar("inicio-todos", true, &|v| { v.todos = true; v.b.sobre = Some(A::Todos(false)); })?;
    let escrever = |v: &mut Janela, t: &str| { v.campo.por(t); v.arquivos = vec![arq("Calendário 2027.xlsx"), arq("Calha.dwg")]; v.listar(); };
    tirar("inicio-busca", true, &|v| escrever(v, "cal"))?;
    tirar("inicio-leva", true, &|v| { v.leva = Some(Leva { i: 1, de: (0.0, 0.0), casa: (0.0, 0.0), vai: true }); v.soltos[1] = Solto { x: 40.0, y: 30.0, z: 1.1 }; v.escolhido = Some(A::Fixo(1)); })?;
    tirar("busca-cheia", false, &|v| escrever(v, "cal"))?;
    tirar("busca-conta", false, &|v| { escrever(v, "1500*12+7,5%"); v.arquivos.clear(); v.listar(); })?;
    tirar("busca-recentes", false, &|v| { v.achados = vec![("Recentes", arq("Contrato.docx"), "3 min".into()), ("Recentes", Achado { tipo: Tipo::Ajuste, chave: "sound".into(), nome: "Som".into(), detalhe: "Ajustes do Windows".into() }, "2 h".into())]; v.escolhido = Some(A::Achado(0)); })?;
    tirar("busca-vazia", false, &|v| v.achados.clear())
}

#[cfg(test)]
mod testes {
    use super::*;
    fn mon() -> Monitor { let r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 }; Monitor { h: 0, area: r, livre: r, k: 1.0 } }
    fn um(n: usize, inicio: bool) -> Janela {
        let mut v = novo(inicio, &mon());
        v.q = Jeito { colunas: 6, altura: 432.0, icone: 48.0, espaco: 56.0, nomes: true, letra: 12.0, canto: 18.0, lista: "Grid".into(), conta: true, lados: vec![0, 4] };
        v.w = 6.0 * 104.0 + 36.0; v.todos = false; v.fresco = false; v.corpo = 432.0;
        v.fixos = (0..n).map(|i| Fixo { chave: format!("C:\\{i}.exe"), nome: format!("{i}") }).collect();
        v.soltos = vec![PARADO; n];
        v
    }
    #[test] fn as_setas_andam_pela_grade() {
        let mut v = um(8, true);
        v.recentes = vec![busca::arquivo("C:\\a.txt"), busca::arquivo("C:\\b.txt")];
        let mut ir = |k| { v.escolhido = v.passo(k); v.escolhido.unwrap() };
        assert_eq!([ir(VK_DOWN), ir(VK_RIGHT), ir(VK_DOWN), ir(VK_DOWN), ir(VK_RIGHT), ir(VK_DOWN), ir(VK_UP), ir(VK_UP)], [A::Fixo(0), A::Fixo(1), A::Fixo(7), A::Arquivo(0), A::Arquivo(1), A::Arquivo(1), A::Fixo(7), A::Fixo(1)]);
        v.escolhido = Some(A::Fixo(5)); assert_eq!(v.passo(VK_RIGHT), Some(A::Fixo(6)));
        v.escolhido = Some(A::Fixo(0)); assert_eq!((v.passo(VK_LEFT), v.passo(VK_UP)), (Some(A::Fixo(0)), Some(A::Fixo(0))));
    }
    #[test] fn leva_um_fixado() {
        let mut v = um(8, true);
        let h = v.q.azulejo();
        let c = |i: usize| (LADO + (i % 6) as f32 * 104.0 + 52.0, 29.0 + (i / 6) as f32 * h + h / 2.0);
        v.leva = Some(Leva { i: 1, de: c(1), casa: v.da_grade(1), vai: false });
        v.levar(c(1).0 + 3.0, c(1).1, Jan(0));
        assert!(!v.leva.as_ref().unwrap().vai);
        v.levar(c(3).0, c(3).1, Jan(0));
        let nomes = |v: &Janela| v.fixos.iter().map(|f| f.nome.clone()).collect::<String>();
        assert_eq!((nomes(&v), v.leva.as_ref().unwrap().i), ("02314567".into(), 3));
        // Os vizinhos partem de onde estavam, e ele fica sob a mao.
        assert_eq!((v.soltos[1].x, v.soltos[2].x, v.soltos[3].x), (104.0, 104.0, 0.0));
        v.levar(9000.0, 9000.0, Jan(0));
        assert_eq!(nomes(&v), "02345671");
        v.leva = None;
        for _ in 0..200 { v.mexer(0.016); }
        assert!(v.soltos.iter().all(|s| *s == PARADO));
        // Tirar um faz os de depois deslizarem.
        let mut f = v.fixos.clone(); f.remove(0); v.trocar_fixos(f);
        assert_eq!((v.soltos[0].x, v.soltos[5].x), (104.0, -520.0));
    }
    #[test] fn fica_dentro_da_tela() {
        let v = um(8, true);
        for o in ["Center", "Left", "Right", "Middle"] { let (x, y) = canto(&v, &mon(), o); let h = v.topo() + v.corpo + v.rodape() + 2.0; assert!(x + HALO >= 12.0 && x + HALO + v.w <= 1908.0 && y + HALO >= 40.0 && y + HALO + h <= 1068.0, "{o}"); }
    }
    #[test] fn a_lista_da_busca() {
        let mut v = um(0, false);
        v.campo.por("2+2"); v.listar();
        assert_eq!((v.achados[0].1.chave.as_str(), v.achados.last().unwrap().0, v.escolhido), ("4", "Web", Some(A::Achado(0))));
        // Quem estava escolhido continua, mesmo com outros antes dele.
        v.escolhido = Some(A::Achado(v.achados.len() - 1));
        v.arquivos = vec![busca::arquivo("C:\\x.txt")]; v.listar();
        assert_eq!(v.escolhido, Some(A::Achado(v.achados.len() - 1)));
        let (r, alto) = v.arranjo();
        assert!(alto > 0.0 && r.windows(2).all(|p| p[1].0.y >= p[0].0.y - 2.0));
    }
    #[test] fn a_primeira_lista() {
        let mut f = vec![Fixo { chave: "C:\\a.exe".into(), nome: "Paint".into() }];
        let v = busca::ler_apps();
        completar(&mut f, &v);
        let n = f.len(); completar(&mut f, &v);
        assert!(n == f.len() && f.iter().filter(|x| x.nome == "Paint").count() == 1);
    }
}
