//! O icone de cada programa: os programas de um lado; do outro, a colecao, a imagem da pessoa ou o icone original.
use super::icones::{self, Icone};
use super::nomes::{self, Fonte};
use super::{CASA, ajustes, baixar, busca, dock, iniciar, programas};
use crate::files::campo::{Campo, Fez};
use crate::files::escolher::Escolha;
use crate::janela::Fazer;
use crate::menu::{Item, item, risco};
use crate::snap::peca::*;
use crate::snap::tomada::{self, alt, larg};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, LazyLock};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const LARGO: f32 = 980.0; const ALTO: f32 = 680.0; const LADO: f32 = 290.0; const LINHA: f32 = 48.0; const PECA: f32 = 98.0; const TITULO: f32 = 32.0; const TOPO_L: f32 = 122.0; const TOPO_D: f32 = 226.0; const PE: f32 = 50.0;
const TODAS: &str = "Todas as categorias"; const OUTRAS: &str = "Outros";
static CATEGORIAS: LazyLock<Vec<(&str, Vec<&str>)>> = LazyLock::new(|| include_str!("categorias.txt").lines().filter(|l| !l.trim().is_empty()).map(|l| { let mut p = l.trim().split('|'); (p.next().unwrap(), p.collect()) }).collect());

#[derive(Clone)]
struct App { chave: String, nome: String, fonte: Fonte, icone: Option<String> }
impl App {
    fn ler(chave: String, nome: String) -> App { let (fonte, icone) = nomes::olhar(&chave, &nome); App { chave, nome, fonte, icone } }
    fn estado(&self) -> String {
        match (self.fonte, &self.icone) {
            (Fonte::Imagem, _) => "Imagem escolhida por você".into(), (Fonte::Original, _) => "Ícone original, escolhido por você".into(),
            (Fonte::Colecao, i) => format!("Escolhido por você: {}", i.as_deref().unwrap_or("")),
            (Fonte::Sozinho, None) => if ajustes::sim("IconPack") { "Sem ícone na coleção" } else { "Ícone original" }.into(),
            (Fonte::Sozinho, Some(i)) => format!("Automático: {i}"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { CampoApps, CampoIcones, Filtro(usize), App(usize), Icone(usize), Categoria, Sozinho, Original, Imagem, Pasta, Baixar, Fechar, Min }
enum Fila { Titulo(String), Icones(Vec<usize>) }
#[derive(Clone, PartialEq, Eq, Hash)]
enum Pede { App(String, String), Colecao(String) }
struct Trocar { apps: Vec<App>, vistos: Vec<usize>, qual: Option<usize>, quer: Option<(String, String)>, lendo: bool, filtro: usize, de_apps: Campo, de_icones: Campo, foco: Option<bool>, aceso: bool, todos: Arc<Vec<String>>, categoria: String, sugestoes: Vec<String>, filas: Vec<Fila>, colunas: usize, rolou: (f32, f32), sobra: (f32, f32), bot: Botoes<Ac>, figuras: HashMap<Pede, Option<Arc<Icone>>>, pede: Option<Sender<Pede>>, conta: Option<String>, baixando: bool, px: u32 }
type Recado = Box<dyn FnOnce(&mut Trocar, Jan)>;
thread_local! { static ABERTA: Cell<isize> = const { Cell::new(0) }; static RECADOS: RefCell<Vec<Recado>> = const { RefCell::new(vec![]) }; }
const RECADO: usize = 1; const PISCA: usize = 2; const CONTA: usize = 3;
fn com(f: impl FnOnce(&mut Trocar, Jan) + 'static) { let j = Jan(ABERTA.get()); if j.viva() { RECADOS.with_borrow_mut(|r| r.push(Box::new(f))); j.avisar(RECADO); } }
/// `quem`: ja com este programa escolhido.
pub fn abrir(quem: Option<(String, String)>) {
    let j = Jan(ABERTA.get());
    if j.viva() { if let Some(q) = quem { com(move |t, j| { t.quer = Some(q); t.achar_pedido(j); }); } unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } let _ = SetForegroundWindow(j.h()); } return; }
    let m = tomada::sob_o_mouse();
    let (l, a) = (((LARGO * m.k) as i32).min(larg(m.livre)), ((ALTO * m.k) as i32).min(alt(m.livre)));
    let (x, y) = (m.livre.left + (larg(m.livre) - l) / 2, m.livre.top + (alt(m.livre) - a) / 2);
    let (manda, recebe) = mpsc::channel::<Pede>();
    let px = (76.0 * m.k).ceil() as u32;
    crate::casco::em_outra_linha(move || for p in recebe { let i = carregar(&p, px); if !super::entregar(Box::new(move || com(move |t, j| { t.figuras.insert(p, i); j.redesenhar(); }))) { return; } });
    let mut t = Trocar::nova(px);
    t.pede = Some(manda); t.quer = quem;
    let Ok(j) = crate::snap::peca::abrir(Molde { titulo: "Ícones dos programas".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, comum: true, minimo: (760.0, 480.0), modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, t) else { return };
    ABERTA.set(j.0);
    unsafe { DragAcceptFiles(j.h(), true); }
    j.mostrar(true);
    ler_programas();
}
fn carregar(p: &Pede, px: u32) -> Option<Arc<Icone>> { match p { Pede::App(c, n) => icones::ler(c, n, px), Pede::Colecao(n) => icones::da_pasta(n, px) } }
/// Os da dock primeiro: o mesmo programa pode vir tambem pela lista do Windows.
fn ler_programas() {
    let fixos = ajustes::fixos();
    crate::casco::em_outra_linha(move || {
        let v = programas_todos(fixos.into_iter().map(|f| (f.chave, f.nome)).collect());
        super::entregar(Box::new(move || com(move |t, j| { let antes = t.qual.map(|i| (t.apps[i].chave.clone(), t.apps[i].nome.clone())); t.apps = v; t.lendo = false; t.qual = None; t.quer = t.quer.take().or(antes); t.filtrar(); t.achar_pedido(j); })));
    });
}
fn programas_todos(fixos: Vec<(String, String)>) -> Vec<App> {
    let lista = busca::ler_apps();
    let mut vistos = std::collections::HashSet::new();
    let mut v: Vec<App> = fixos.into_iter().chain(lista.iter().filter(|a| e_programa(&a.a.chave) && !a.desinstala()).map(|a| (a.a.chave.clone(), a.a.nome.clone()))).filter(|a| vistos.insert(nomes::mesmo(&a.0))).map(|a| App::ler(a.0, a.1)).collect();
    v.sort_by_cached_key(|a| nomes::simples(&a.nome));
    v
}
/// Ajudas, sites e documentos tambem estao na lista do Windows, mas nao sao programas.
fn e_programa(chave: &str) -> bool {
    let b = chave.to_lowercase();
    if b.starts_with("http") || b.starts_with("file:") { return false; }
    if b.contains('!') || b.contains("_crx_") || b.starts_with("macdesk:") { return true; }
    let alvo = if b.contains('\\') { b } else { programas::ligacao(&format!("shell:AppsFolder\\{chave}")).0.to_lowercase() };
    ![".url", ".pdf", ".chm", ".txt", ".html", ".htm", ".ini", ".rtf", ".md"].iter().any(|e| alvo.ends_with(e)) && !std::path::Path::new(&alvo).is_dir()
}
/// Os nomes que servem, do melhor para o pior: os que comecam com o texto, e antes os mais curtos.
fn procurar(todos: &[String], texto: &str) -> Vec<usize> {
    let (plano, junto) = (nomes::simples(texto.trim()), nomes::junto(texto));
    let mut v: Vec<(bool, usize, usize)> = todos.iter().enumerate().filter_map(|(i, n)| { let em = nomes::simples(n).find(&plano); (em.is_some() || !junto.is_empty() && nomes::junto(n).contains(&junto)).then_some((em != Some(0), n.chars().count(), i)) }).collect();
    v.sort();
    v.into_iter().map(|x| x.2).collect()
}
fn da_categoria(todos: &[String], c: &str) -> Vec<usize> {
    if c == TODAS { return (0..todos.len()).collect(); }
    if c != OUTRAS { return CATEGORIAS.iter().find(|x| x.0 == c).map_or(vec![], |x| x.1.iter().filter_map(|n| todos.iter().position(|t| t.eq_ignore_ascii_case(n))).collect()); }
    let ha: std::collections::HashSet<String> = CATEGORIAS.iter().flat_map(|c| &c.1).map(|n| n.to_lowercase()).collect();
    (0..todos.len()).filter(|i| !ha.contains(&todos[*i].to_lowercase())).collect()
}
/// Por toda parte: dock, iniciar e as listas daqui.
fn mudou() { nomes::esquecer(); iniciar::esquecer_icones(); dock::acertar(); }

impl Trocar {
    fn nova(px: u32) -> Trocar { Trocar { apps: vec![], vistos: vec![], qual: None, quer: None, lendo: true, filtro: 0, de_apps: Campo::default(), de_icones: Campo::default(), foco: None, aceso: true, todos: nomes::todos(), categoria: TODAS.into(), sugestoes: vec![], filas: vec![], colunas: 6, rolou: (0.0, 0.0), sobra: (0.0, 0.0), bot: Botoes::default(), figuras: HashMap::new(), pede: None, conta: None, baixando: false, px } }
    fn filtrar(&mut self) {
        let t = nomes::simples(self.de_apps.texto().trim());
        self.vistos = (0..self.apps.len()).filter(|i| { let a = &self.apps[*i]; nomes::simples(&a.nome).contains(&t) && match self.filtro { 1 => a.fonte != Fonte::Sozinho, 2 => a.fonte == Fonte::Sozinho && a.icone.is_none(), _ => true } }).collect();
    }
    fn achar_pedido(&mut self, j: Jan) {
        if let Some((c, n)) = self.quer.take() {
            let m = nomes::mesmo(&c);
            let i = self.apps.iter().position(|a| nomes::mesmo(&a.chave) == m).unwrap_or_else(|| { self.apps.push(App::ler(c.clone(), n.clone())); self.apps.len() - 1 });
            // A lista ainda vem: o pedido continua valendo depois dela.
            if self.lendo { self.quer = Some((c, n)); }
            self.de_apps.por(""); self.filtro = 0; self.filtrar();
            if let Some(p) = self.vistos.iter().position(|v| *v == i) { self.rolou.0 = (p as f32 * LINHA - 160.0).max(0.0); }
            self.escolher(i, j);
        } else if self.qual.is_none() && !self.apps.is_empty() { self.escolher(self.vistos.first().copied().unwrap_or(0), j); }
        j.redesenhar();
    }
    fn escolher(&mut self, i: usize, j: Jan) {
        self.qual = Some(i); self.sugestoes.clear(); self.de_icones.por(""); self.rolou.1 = 0.0; self.montar();
        let a = self.apps[i].clone();
        crate::casco::em_outra_linha(move || { let v = nomes::sugerir(&a.chave, &a.nome, 12); super::entregar(Box::new(move || com(move |t, j| if t.qual.is_some_and(|q| t.apps[q].chave == a.chave) { t.sugestoes = v; t.montar(); j.redesenhar(); }))); });
        j.redesenhar();
    }
    /// As fileiras da direita.
    fn montar(&mut self) {
        let mut f = vec![];
        let n = self.colunas.max(1);
        let mut por = |t: &str, v: Vec<usize>| if !v.is_empty() { f.push(Fila::Titulo(t.into())); f.extend(v.chunks(n).map(|c| Fila::Icones(c.to_vec()))); };
        let texto = self.de_icones.texto();
        if !texto.trim().is_empty() { por("Resultados", procurar(&self.todos, &texto)); }
        else {
            if self.categoria == TODAS { por("Sugestões", self.sugestoes.iter().filter_map(|s| self.todos.iter().position(|t| t == s)).take(n * 2).collect()); }
            por(&self.categoria, da_categoria(&self.todos, &self.categoria));
        }
        self.filas = f;
    }
    fn figura(&mut self, p: Pede) -> Option<Arc<Icone>> {
        if let Some(i) = self.figuras.get(&p) { return i.clone(); }
        // Nas fotos nao ha quem traga depois.
        let i = match &self.pede { Some(m) => { let _ = m.send(p.clone()); None } None => carregar(&p, self.px) };
        self.figuras.insert(p, i.clone());
        i
    }
    fn trocar(&mut self, j: Jan, f: impl FnOnce(&App) -> Result<(), String> + Send + 'static) {
        let Some(a) = self.qual.map(|i| self.apps[i].clone()) else { return };
        // Ler a imagem e o disco pode demorar.
        crate::casco::em_outra_linha(move || { let r = f(&a); nomes::esquecer(); let novo = App::ler(a.chave.clone(), a.nome.clone()); super::entregar(Box::new(move || { mudou(); com(move |t, j| {
            match r { Ok(()) => t.conta = None, Err(e) => { t.conta = Some(format!("Não deu para usar este ícone: {e}")); j.tempo(CONTA, 7000); } }
            t.figuras.retain(|p, _| !matches!(p, Pede::App(c, _) if *c == novo.chave));
            if let Some(x) = t.apps.iter_mut().find(|x| x.chave == novo.chave) { *x = novo; }
            j.redesenhar();
        }) })); });
        j.redesenhar();
    }
    fn usar(&mut self, j: Jan, i: usize) { if let Some(n) = self.todos.get(i).cloned() { self.trocar(j, move |a| { nomes::escolher(&a.chave, &a.nome, Some(&n)); Ok(()) }); } }
    fn usar_imagem(&mut self, j: Jan, c: String) { self.trocar(j, move |a| nomes::por_imagem(&a.chave, &c)); }
    fn fazer(&mut self, j: Jan, a: Ac) {
        match a {
            Ac::Filtro(n) => { self.filtro = n; self.rolou.0 = 0.0; self.filtrar(); }
            Ac::App(i) => self.escolher(i, j),
            Ac::Icone(i) => self.usar(j, i),
            Ac::Sozinho => self.trocar(j, |a| { nomes::escolher(&a.chave, &a.nome, None); Ok(()) }),
            Ac::Original => self.trocar(j, |a| { nomes::escolher(&a.chave, &a.nome, Some("")); Ok(()) }),
            Ac::Imagem => { let t = format!("Ícone de {}", self.qual.map_or("", |i| &self.apps[i].nome)); adiar(move || super::opcoes::perguntar(j, move || Escolha::de_arquivo(&t, "Usar", "Imagens (*.svg;*.png;*.ico;*.jpg;*.webp;*.bmp)", &["*.svg", "*.png", "*.ico", "*.jpg", "*.jpeg", "*.webp", "*.bmp"]), |c| com(move |t, j| t.usar_imagem(j, c)))); }
            Ac::Pasta => { let p = ajustes::pasta().join("icones"); let _ = std::fs::create_dir_all(&p); crate::casa::pedir_pasta(&p.display().to_string()); }
            Ac::Categoria => {
                let atual = self.categoria.clone();
                adiar(move || {
                    let nomes: Vec<&str> = [TODAS].into_iter().chain(CATEGORIAS.iter().map(|c| c.0)).chain([OUTRAS]).collect();
                    let mut v: Vec<Item> = nomes.iter().enumerate().map(|(i, n)| item("", *n, *n == atual, Fazer::Escolha(i))).collect();
                    v.insert(1, risco());
                    let r = menu(v);
                    if let Some(n) = r { let c = nomes[n].to_string(); com(move |t, j| { t.categoria = c; t.de_icones.por(""); t.rolou.1 = 0.0; t.montar(); j.redesenhar(); }); }
                });
            }
            Ac::Baixar => if !std::mem::replace(&mut self.baixando, true) {
                self.conta = Some("Baixando…".into());
                crate::casco::em_outra_linha(|| {
                    let vez = Cell::new(0);
                    let r = baixar::rodar(&|p| { let n = (p * 100.0) as i32; if vez.replace(n) != n { super::entregar(Box::new(move || com(move |t, j| { t.conta = Some(format!("Baixando… {n}%")); j.redesenhar(); }))); } });
                    super::entregar(Box::new(move || { if r.as_ref().is_ok_and(|n| *n > 0) { mudou(); ler_programas(); } com(move |t, j| {
                        t.baixando = false; t.todos = nomes::todos(); t.montar(); t.figuras.clear();
                        t.conta = Some(match r { Ok(0) => "Você já tem todos os ícones".into(), Ok(1) => "1 ícone novo".into(), Ok(n) => format!("{n} ícones novos"), Err(_) => "Não deu para baixar. Confira a internet e tente de novo".into() });
                        j.tempo(CONTA, 7000); j.redesenhar();
                    }); }));
                });
            },
            Ac::Fechar => j.fechar(),
            Ac::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            Ac::CampoApps | Ac::CampoIcones => {}
        }
    }
    fn focar(&mut self, j: Jan, f: Option<bool>) { self.foco = f; self.aceso = true; if f.is_some() { j.tempo(PISCA, 530); } else { j.parar(PISCA); } }
    /// O texto de um dos campos mudou.
    fn escreveu(&mut self, icones: bool) { if icones { self.rolou.1 = 0.0; self.montar(); } else { self.rolou.0 = 0.0; self.filtrar(); } }
    fn campo(&mut self, d: &Tela, t: &Tema, q: Area, icones: bool, vazio: &str, v: &mut Vec<(Area, Ac, &'static str)>) {
        let vivo = self.foco == Some(icones);
        d.cheio(q, 8.0, t.sobre);
        if vivo { d.contorno(q, 8.0, t.destaque, 1.5); }
        d.simbolo("\u{E721}", area(q.x + 6.0, q.y, 22.0, q.h), 12.0, t.fraco);
        let c = if icones { &mut self.de_icones } else { &mut self.de_apps };
        if c.vazio() && !vivo { d.texto(vazio, area(q.x + 32.0, q.y, q.w - 40.0, q.h), 12.5, false, Lado::Esq, t.fraco); }
        c.pintar(d, t, area(q.x + 32.0, q.y, q.w - 42.0, q.h), 12.5, vivo, self.aceso, false);
        v.push((q, if icones { Ac::CampoIcones } else { Ac::CampoApps }, ""));
    }
}
impl Peca for Trocar {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let mut v = vec![];
        if d.imagens.borrow().len() > 700 { d.imagens.borrow_mut().clear(); }
        if self.figuras.len() > 900 { self.figuras.clear(); }
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        let em = self.bot.sobre;
        // A colecao.
        let (x, dir) = (LADO + 22.0, w - 20.0);
        let colunas = (((dir - x) / PECA) as usize).max(1);
        if colunas != self.colunas || self.filas.is_empty() { self.colunas = colunas; self.montar(); }
        let fim = h - PE;
        let folga = (dir - x - colunas as f32 * PECA) / colunas as f32;
        let alto = |f: &Fila| if matches!(f, Fila::Titulo(_)) { TITULO } else { PECA };
        let total: f32 = self.filas.iter().map(alto).sum();
        self.sobra.1 = (total - (fim - TOPO_D)).max(0.0); self.rolou.1 = self.rolou.1.min(self.sobra.1);
        let atual = self.qual.and_then(|i| self.apps[i].icone.clone());
        let mut quer = vec![];
        { let mut y = TOPO_D - self.rolou.1; for f in &self.filas { let a = alto(f); if y + a > TOPO_D && y < fim { quer.push((y, match f { Fila::Titulo(s) => Fila::Titulo(s.clone()), Fila::Icones(i) => Fila::Icones(i.clone()) })); } y += a; } }
        let todos = self.todos.clone();
        d.cortar(area(LADO, TOPO_D, w - LADO, fim - TOPO_D), || {
            for (y, f) in quer { match f {
                Fila::Titulo(s) => d.texto(&s, area(x + 6.0, y + 4.0, 400.0, 24.0), 12.5, true, Lado::Esq, t.fraco),
                Fila::Icones(i) => for (n, i) in i.into_iter().enumerate() {
                    let q = area(x + n as f32 * (PECA + folga), y, PECA + folga, PECA).folga(-3.0);
                    let este = atual.as_deref() == Some(todos[i].as_str());
                    if este { d.cheio(q, 10.0, Tinta { a: 0.25, ..t.destaque }); d.contorno(q, 10.0, t.destaque, 1.5); } else if em == Some(Ac::Icone(i)) { d.cheio(q, 10.0, t.sobre); }
                    if let Some(f) = self.figura(Pede::Colecao(todos[i].clone())) { icones::por(d, &f, area(q.x + (q.w - 54.0) / 2.0, q.y + 8.0, 54.0, 54.0), 1.0); }
                    d.texto(&todos[i], area(q.x + 5.0, q.y + 66.0, q.w - 10.0, 20.0), 11.0, false, Lado::Meio, t.texto);
                    v.push((q, Ac::Icone(i), ""));
                },
            } }
        });
        v.retain(|b| b.0.y + b.0.h > TOPO_D && b.0.y < fim);
        if self.filas.is_empty() { d.texto(if self.todos.is_empty() { "A pasta de ícones está vazia. Baixe a biblioteca no botão abaixo." } else { "Nenhum ícone com esse nome" }, area(x, TOPO_D, dir - x, 90.0), 13.0, false, Lado::Meio, t.fraco); }
        if self.sobra.1 > 0.0 { let m = fim - TOPO_D; let l = (m * m / (m + self.sobra.1)).max(30.0); d.cheio(area(w - 8.0, TOPO_D + (m - l) * self.rolou.1 / self.sobra.1, 5.0, l), 2.5, t.trilho); }
        // O programa escolhido.
        let a = self.qual.map(|i| self.apps[i].clone());
        if let Some(a) = &a { if let Some(f) = self.figura(Pede::App(a.chave.clone(), a.nome.clone())) { icones::por(d, &f, area(x + 4.0, 46.0, 76.0, 76.0), 1.0); } }
        d.texto(a.as_ref().map_or("Escolha um programa", |a| &a.nome), area(x + 98.0, 44.0, dir - x - 98.0, 28.0), 18.0, true, Lado::Esq, t.texto);
        d.texto(&a.as_ref().map_or(String::new(), |a| a.estado()), area(x + 98.0, 70.0, dir - x - 98.0, 18.0), 12.5, false, Lado::Esq, t.fraco);
        let mut bx = x + 98.0;
        for (n, ac, vale) in [("Automático", Ac::Sozinho, a.as_ref().is_some_and(|a| a.fonte != Fonte::Sozinho)), ("Ícone original", Ac::Original, a.as_ref().is_some_and(|a| a.fonte != Fonte::Original)), ("Escolher imagem…", Ac::Imagem, a.is_some())] {
            let l = d.medida(n, 13.0, false).ceil() + 28.0; let q = area(bx, 96.0, l, 28.0);
            pilula(d, &t, q, n, None, em == Some(ac), vale); if vale { v.push((q, ac, "")); } bx += l + 8.0;
        }
        d.texto("Ou solte uma imagem aqui", area(bx + 6.0, 96.0, (dir - bx - 6.0).max(0.0), 28.0), 12.0, false, Lado::Esq, t.fraco);
        let nome = format!("{}  ⌄", self.categoria);
        let l = d.medida(&nome, 12.5, false).ceil() + 26.0;
        self.campo(d, &t, area(x, 142.0, dir - x - l - 10.0, 32.0), true, "Buscar um ícone", &mut v);
        let q = area(dir - l, 143.0, l, 30.0); d.cheio(q, 8.0, if em == Some(Ac::Categoria) { t.aberto } else { t.sobre }); d.texto(&nome, q, 12.5, false, Lado::Meio, t.texto); v.push((q, Ac::Categoria, ""));
        d.linha(x, 188.0, dir - x, t.sobre);
        d.texto("Clique em um ícone para usar", area(x + 6.0, 194.0, 400.0, 26.0), 12.0, false, Lado::Esq, t.fraco);
        // O pe.
        d.linha(LADO, fim, w - LADO, t.sobre);
        let mut bx = dir;
        for (n, ac, vale) in [(if self.todos.is_empty() { "Baixar biblioteca" } else { "Baixar ícones novos" }, Ac::Baixar, !self.baixando), ("Abrir pasta", Ac::Pasta, true)] { let l = d.medida(n, 13.0, false).ceil() + 28.0; let q = area(bx - l, fim + 11.0, l, 28.0); pilula(d, &t, q, n, None, em == Some(ac), vale); if vale { v.push((q, ac, "")); } bx -= l + 8.0; }
        d.texto(&self.conta.clone().unwrap_or_else(|| format!("{} ícones", self.todos.len())), area(x + 6.0, fim + 11.0, bx - x - 14.0, 28.0), 12.5, false, Lado::Esq, t.fraco);
        // Os programas.
        d.cheio(area(0.0, 0.0, LADO, h), 0.0, t.lado); d.cheio(area(LADO - 1.0, 0.0, 1.0, h), 0.0, t.sobre);
        d.texto("Ícones dos programas", area(18.0, 8.0, 220.0, 30.0), 13.0, true, Lado::Esq, t.fraco);
        self.sobra.0 = (self.vistos.len() as f32 * LINHA + 8.0 - (h - TOPO_L)).max(0.0); self.rolou.0 = self.rolou.0.min(self.sobra.0);
        let de = (self.rolou.0 / LINHA) as usize;
        let ate = (de + ((h - TOPO_L) / LINHA) as usize + 2).min(self.vistos.len());
        let mut lado = vec![];
        d.cortar(area(0.0, TOPO_L, LADO, h - TOPO_L), || for n in de..ate {
            let i = self.vistos[n]; let a = self.apps[i].clone();
            let q = area(8.0, TOPO_L + n as f32 * LINHA - self.rolou.0, LADO - 22.0, LINHA - 2.0);
            if self.qual == Some(i) { d.cheio(q, 9.0, t.aberto); } else if em == Some(Ac::App(i)) { d.cheio(q, 9.0, t.cartao); }
            if let Some(f) = self.figura(Pede::App(a.chave.clone(), a.nome.clone())) { icones::por(d, &f, area(q.x + 8.0, q.y + 7.0, 32.0, 32.0), 1.0); }
            d.texto(&a.nome, area(q.x + 50.0, q.y + 4.0, q.w - 56.0, 20.0), 13.0, false, Lado::Esq, t.texto);
            d.texto(&a.estado(), area(q.x + 50.0, q.y + 23.0, q.w - 56.0, 17.0), 11.0, false, Lado::Esq, t.fraco);
            lado.push((q, Ac::App(i), ""));
        });
        lado.retain(|b| b.0.y + b.0.h > TOPO_L);
        // Em cima, para valerem antes de uma linha cortada ao meio.
        self.campo(d, &t, area(12.0, 42.0, LADO - 25.0, 30.0), false, "Buscar um programa", &mut lado);
        let s = if let Some(Ac::Filtro(n)) = em { Some(n) } else { None };
        for (n, a) in segmentos(d, &t, LADO - 13.0, 95.0, &["Todos", "Escolhidos", "Sem ícone"], Some(self.filtro), s).into_iter().enumerate() { lado.push((a, Ac::Filtro(n), "")); }
        v.extend(lado);
        if self.vistos.is_empty() { let s = if self.lendo { "Procurando programas…" } else if !self.de_apps.vazio() { "Nenhum programa com esse nome" } else if self.filtro == 2 { "Todos os programas têm ícone" } else { "Nenhum ícone trocado ainda" }; d.texto(s, area(8.0, TOPO_L, LADO - 16.0, 80.0), 12.5, false, Lado::Meio, t.fraco); }
        if self.sobra.0 > 0.0 { let m = h - TOPO_L; let l = (m * m / (m + self.sobra.0)).max(30.0); d.cheio(area(LADO - 10.0, TOPO_L + (m - l) * self.rolou.0 / self.sobra.0, 5.0, l), 2.5, t.trilho); }
        for (n, (s, a, nome)) in [("\u{E921}", Ac::Min, "Minimizar"), ("\u{E8BB}", Ac::Fechar, "Fechar")].into_iter().enumerate() {
            let q = area(w - 92.0 + n as f32 * 46.0, 0.0, 46.0, 32.0); let em = em == Some(a);
            if em { d.cheio(q, 0.0, if a == Ac::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, q, 10.0, if em && a == Ac::Fechar { tinta(0xFFFFFFFF) } else { t.texto }); v.push((q, a, nome));
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(RECADO) => for f in RECADOS.take() { f(self, j); },
            E::Tempo(PISCA) => self.aceso = !self.aceso,
            E::Tempo(CONTA) => { j.parar(CONTA); if !self.baixando { self.conta = None; } }
            E::Move(x, _) if self.de_apps.puxar(x) | self.de_icones.puxar(x) => {}
            E::Move(x, y) => if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, dupla) => match self.bot.descer(x, y) {
                Some(a @ (Ac::CampoApps | Ac::CampoIcones)) => { let i = a == Ac::CampoIcones; self.focar(j, Some(i)); if i { &mut self.de_icones } else { &mut self.de_apps }.apertar(x, dupla, teclas().1); }
                _ => self.focar(j, None),
            },
            E::Sobe(x, y) => { self.de_apps.soltar(); self.de_icones.soltar(); if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); } }
            E::Roda(n, x, y) => { let (r, s) = if x < LADO { (&mut self.rolou.0, self.sobra.0) } else { (&mut self.rolou.1, self.sobra.1) }; *r = (*r - n * 90.0).clamp(0.0, s); self.bot.mover(x, y); }
            E::Tecla(VK_F) if teclas().0 => { self.focar(j, Some(true)); self.de_icones.todo(); }
            E::Tecla(k) if self.foco.is_some() => {
                let (c, s, _) = teclas(); let i = self.foco == Some(true); self.aceso = true;
                if k == VK_TAB { self.focar(j, Some(!i)); }
                else { match if i { &mut self.de_icones } else { &mut self.de_apps }.tecla(k, c, s) {
                    Fez::Mudou => self.escreveu(i),
                    // O primeiro resultado.
                    Fez::Enter => if i && !self.de_icones.texto().trim().is_empty() { if let Some(n) = procurar(&self.todos, &self.de_icones.texto()).first().copied() { self.usar(j, n); } } else if !i { if let Some(n) = self.vistos.first().copied() { self.escolher(n, j); } },
                    Fez::Esc => { let c = if i { &mut self.de_icones } else { &mut self.de_apps }; if c.vazio() { self.focar(j, None); } else { c.por(""); self.escreveu(i); } }
                    _ => {}
                } }
            }
            E::Letra(c) if self.foco.is_some() => { let i = self.foco == Some(true); self.aceso = true; if (if i { &mut self.de_icones } else { &mut self.de_apps }).letra(c) == Fez::Mudou { self.escreveu(i); } }
            E::Tecla(k @ (VK_UP | VK_DOWN)) => { let p = self.vistos.iter().position(|v| Some(*v) == self.qual); let n = match p { Some(p) if k == VK_UP => p.saturating_sub(1), Some(p) => (p + 1).min(self.vistos.len() - 1), None => 0 }; if let Some(i) = self.vistos.get(n).copied() { let y = n as f32 * LINHA; let m = j.miolo(); let h = alt(m) as f32 / j.k() - TOPO_L; self.rolou.0 = self.rolou.0.min(y).max(y + LINHA - h); self.escolher(i, j); } }
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Cru(WM_DROPFILES, w, _) => {
                let mut b = [0u16; 1024];
                let c = unsafe { let h = HDROP(w as *mut _); let n = DragQueryFileW(h, 0, Some(&mut b)); DragFinish(h); String::from_utf16_lossy(&b[..n as usize]) };
                if !c.is_empty() { self.usar_imagem(j, c); }
            }
            E::Medida | E::Tema | E::Foco(_) => {}
            E::Cru(WM_DESTROY, ..) => { ABERTA.set(0); RECADOS.set(vec![]); self.pede = None; return true; }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if y < 36.0 && self.bot.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
    fn cursor(&self) -> PCWSTR { match self.bot.sobre { Some(Ac::CampoApps | Ac::CampoIcones) => IDC_IBEAM, Some(_) => IDC_HAND, None => IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica().or_else(|| { let Some(Ac::Icone(i)) = self.bot.sobre else { return None }; let n = self.todos.get(i)?; (n.chars().count() > 14).then(|| Some((n.clone(), self.bot.onde(Ac::Icone(i))?)))? }) }
}
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let mut t = Trocar::nova((76.0 * k).ceil() as u32);
    t.apps = ajustes::fixos().into_iter().map(|f| App::ler(f.chave, f.nome)).collect(); t.lendo = false; t.filtrar();
    if let Some(a) = t.apps.first().cloned() { t.qual = Some(0); t.sugestoes = nomes::sugerir(&a.chave, &a.nome, 12); }
    foto(&format!("{destino}\\trocar-{tom}.bmp"), &mut t, LARGO, ALTO, k, 0xFF000000)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn procura_e_categorias() {
        let v: Vec<String> = ["Google Chrome", "Chrome", "Notepad++", "Área de Trabalho", "Meu"].map(String::from).to_vec();
        assert_eq!(procurar(&v, "chrome"), [1, 0]);
        assert_eq!(procurar(&v, "area de"), [3]);
        assert_eq!(procurar(&v, "notepad ++"), [2]);
        assert_eq!(da_categoria(&v, TODAS).len(), 5);
        assert!(da_categoria(&v, OUTRAS).contains(&4) && !da_categoria(&v, OUTRAS).contains(&3));
        assert!(CATEGORIAS.len() > 5 && da_categoria(&v, "Windows").contains(&3));
    }
    #[test] fn so_programas() { assert!(e_programa("a!b") && !e_programa("https://x") && !e_programa("C:\\x\\ajuda.chm")); }
}
