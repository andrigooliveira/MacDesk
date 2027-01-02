//! Os paineis que caem da barra do topo: central, som, redes, Bluetooth, avisos e musica. Uma janela so, que troca de conteudo.
//! O desenho corre duas vezes: a primeira so mede, e o cartao nasce do tamanho certo. O que e lido vem de uma linha a parte.
use crate::idioma::{tr, trf};
use super::avisos::{self, Aviso};
use super::estado::{self, Musica, Tempo, Toque};
use super::icones::{self, Icone};
use super::redes::{self, Achou, Pareado, Radios, Sinal};
use super::som::{self, Programa, Saida};
use super::topo::Q;
use super::{CASA, ajustes, desenhos, programas};
use crate::files::alheias;
use crate::files::campo::{Campo, Fez};
use crate::janela::Fazer;
use crate::menu::{Item, item, risco};
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca, menu};
use crate::snap::tomada::{Monitor, alt};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::GUID;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Qual { Central, Som, Rede, Dentes, Avisos, Musica }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Voltar, Ir(Qual), Abrir(&'static str), Win(u16), SemFio, Dentes, Aviao, Legendas, Cena(u32), Geral, MudoGeral, Programa(usize), MudoDe(usize), Saida(usize), Procurar, Rede(usize), Mais(usize), Senha, Sozinha, Cancelar, Entrar, Par(usize), Limpar, LimparDe(usize), Tirar(usize), Aviso(usize), Mes(i32), Hoje, Toca(Toque), Fonte, Pular, Pausa, Cancela }

// ---- O que se le ----

#[derive(Clone)]
struct Cena { id: u32, nome: String, icone: usize, cor: usize }
#[derive(Default)]
struct Dados { som: Option<(f32, bool)>, saidas: Vec<Saida>, programas: Vec<Programa>, radios: Radios, rede: String, cabo: bool, com_quem: Option<String>, achou: Achou, sinais: Vec<Sinal>, pareados: Vec<Pareado>, /** Por fora, se ja leu; por dentro, se o Windows deixou. */ avisos: Option<Option<Vec<Aviso>>>,
    musica: Option<Musica>, capa: Option<Arc<Icone>>, fonte: Option<Arc<Icone>>, tempo: Option<Tempo>, bateria: Option<(u8, bool)>, economia: bool, legendas: bool, cenas: Vec<Cena>, cena: u32 }
enum Ordem { Ler(Qual), Geral(f32), MudoGeral, Programa(String, f32), Mudo(String, bool), Saida(String), SemFio(bool), Dentes(bool), Aviao(bool), Procurar, Desligar, Esquecer(String), Tirar(Vec<u32>), Toca(Toque), Pular(f64) }

fn legendas() -> Vec<isize> { alheias::de_cima().into_iter().filter(|n| alheias::programa(*n).as_deref() == Some("livecaptions")).collect() }
/// A linha que le e obedece. Acaba quando o painel fecha.
fn linha(r: Receiver<Ordem>, de: u32) {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let (mut qual, mut volta, mut feitas) = (Qual::Central, 0u32, 0u32);
    let (mut progs, mut avs, mut capa_de): (Vec<Programa>, Vec<Aviso>, Option<String>) = (vec![], vec![], None);
    let dar = |feitas: u32, f: Box<dyn FnOnce(&mut Dados) + Send>| super::entregar(Box::new(move || com(de, move |p, j| { if feitas == p.mandadas { f(&mut p.d); } j.redesenhar(); })));
    loop {
        let mut v = match r.recv_timeout(Duration::from_secs(1)) { Ok(o) => vec![o], Err(RecvTimeoutError::Timeout) => vec![], Err(_) => return };
        v.extend(r.try_iter());
        feitas += v.len() as u32;
        let arrasta = !v.is_empty() && v.iter().all(|o| matches!(o, Ordem::Geral(_) | Ordem::Programa(..) | Ordem::Pular(_)));
        // De uma barra puxada, so o ultimo lugar interessa.
        let ultimo = v.len().saturating_sub(1);
        for (i, o) in v.into_iter().enumerate() { match o {
            Ordem::Geral(_) | Ordem::Programa(..) | Ordem::Pular(_) if arrasta && i < ultimo => {}
            Ordem::Ler(q) => { (volta, qual) = (0, q); if q == Qual::Rede { redes::procurar(); } }
            Ordem::Geral(x) => som::por_geral(x), Ordem::MudoGeral => som::mudo_geral(), Ordem::Programa(e, x) => som::por_programa(&e, x), Ordem::Mudo(e, m) => som::mudo_programa(&e, m), Ordem::Saida(id) => som::usar(&id),
            Ordem::SemFio(s) => { redes::por_sem_fio(s); std::thread::sleep(Duration::from_millis(500)); volta = 0; } Ordem::Dentes(s) => { redes::por_dentes(s); std::thread::sleep(Duration::from_millis(600)); volta = 0; } Ordem::Aviao(s) => { redes::por_aviao(s); std::thread::sleep(Duration::from_millis(600)); volta = 0; }
            Ordem::Procurar => { redes::procurar(); volta = 0; } Ordem::Desligar => { redes::desligar_rede(); std::thread::sleep(Duration::from_millis(700)); volta = 0; } Ordem::Esquecer(p) => { redes::esquecer(&p); std::thread::sleep(Duration::from_millis(400)); volta = 0; }
            Ordem::Tirar(ids) => { avisos::tirar(&ids); volta = 0; }
            Ordem::Toca(t) => { estado::mandar(t); std::thread::sleep(Duration::from_millis(400)); volta = 0; } Ordem::Pular(s) => { estado::pular(s); }
        } }
        if arrasta { continue; }
        let cada = |n: u32| volta % n == 0;
        // As redes a cada 10 segundos, com a busca pedida 3 antes; logo depois de abrir ou pedir, a resposta chega em 3.
        if qual == Qual::Rede && volta % 10 == 7 { redes::procurar(); }
        let ok = match qual {
            Qual::Som => { let (g, s) = (som::geral(), som::saidas()); progs = som::dos_programas(&progs); let p = progs.clone(); dar(feitas, Box::new(move |d| { d.som = g; d.saidas = s; d.programas = p; })) }
            Qual::Rede if cada(10) || volta == 3 => { let (r, (a, s), n, c) = (redes::radios(), redes::sinais(), redes::nome_da_rede().unwrap_or_default(), estado::rede() == estado::Rede::Cabo); dar(feitas, Box::new(move |d| { d.radios = r; d.achou = a; d.sinais = if r.sem_fio == Some(false) { vec![] } else { s }; d.rede = n; d.cabo = c; })) }
            Qual::Dentes if cada(3) => { let r = redes::radios(); let p = if r.dentes == Some(true) { redes::pareados() } else { vec![] }; dar(feitas, Box::new(move |d| { d.radios = r; d.pareados = p; })) }
            Qual::Avisos if cada(2) => { let v = avisos::ler(&avs); avs = v.clone().unwrap_or_default(); dar(feitas, Box::new(move |d| d.avisos = Some(v))) }
            Qual::Central | Qual::Musica => {
                let (g, m) = (som::geral(), estado::musica());
                let t = if qual == Qual::Musica { estado::tempo() } else { None };
                let titulo = m.as_ref().map(|m| format!("{}\n{}", m.titulo, m.fonte));
                let nova = (titulo != capa_de).then(|| { let c = m.as_ref().and_then(|_| estado::capa()); let f = m.as_ref().and_then(|m| super::topo::achar_fonte(&m.fonte)).and_then(|c| icones::ler(&c, &programas::nome(&c), 64)); (c, f) });
                capa_de = titulo;
                let resto = (qual == Qual::Central && cada(2)).then(|| {
                    let r = redes::radios();
                    let a = if crate::casa::ligado("tv") && ajustes::sim("ShowScenes") { crate::tv::ajustes::Ajustes::abrir() } else { Default::default() };
                    let c: Vec<Cena> = a.cenarios.iter().filter(|c| !c.oculto).map(|c| Cena { id: c.id, nome: c.nome.clone(), icone: c.icone, cor: c.cor }).collect();
                    (r, if r.dentes == Some(true) { redes::com_quem() } else { None }, redes::nome_da_rede().unwrap_or_default(), estado::rede(), estado::bateria(), estado::economia(), !legendas().is_empty(), c, a.agora)
                });
                dar(feitas, Box::new(move |d| { d.som = g; d.musica = m; d.tempo = t; if let Some((c, f)) = nova { d.capa = c; d.fonte = f; } if let Some((r, q, n, e, b, s, l, c, a)) = resto { d.radios = r; d.com_quem = q; d.rede = n; d.cabo = e == estado::Rede::Cabo; d.bateria = b; d.economia = s; d.legendas = l; d.cenas = c; d.cena = a; } }))
            }
            _ => true,
        };
        if !ok { return; }
        volta += 1;
    }
}

// ---- A folha, onde tudo e desenhado de cima para baixo ----

struct Folha<'a> { d: &'a Tela, t: Tema, claro: bool, x: f32, w: f32, y: f32, b: Vec<(Area, A, &'static str)>, sobre: Option<A>, corte: Option<Area> }
const BRANCO: u32 = 0xFFFFFFFF;
impl Folha<'_> {
    fn texto(&self, t: &str, a: Area, tam: f32, forte: bool, c: Tinta) { self.d.texto(t, a, tam, forte, Lado::Esq, c); }
    fn botao(&mut self, a: Area, q: A, dica: &'static str) { let a = match self.corte { Some(c) => { let (t, b) = (a.y.max(c.y), (a.y + a.h).min(c.y + c.h)); if b <= t { return; } area(a.x, t, a.w, b - t) } None => a }; self.b.push((a, q, dica)); }
    fn em(&self, q: A) -> bool { self.sobre == Some(q) }
    fn circulo(&self) -> Tinta { tinta(if self.claro { 0x1C000000 } else { 0x30FFFFFF }) }
    fn realce(&self) -> Tinta { tinta(if self.claro { 0x14000000 } else { 0x28FFFFFF }) }
    /// Um simbolo num circulo: azul quando esta ligado.
    fn disco(&self, x: f32, y: f32, tam: f32, s: &str, sim: bool) { self.d.bola(x + tam / 2.0, y + tam / 2.0, tam / 2.0, if sim { self.t.destaque } else { self.circulo() }); self.d.simbolo(s, area(x, y, tam, tam), tam * 0.5, if sim { tinta(BRANCO) } else { self.t.texto }); }
    fn redondo(&mut self, x: f32, y: f32, tam: f32, s: &str, q: A, dica: &'static str) { let a = area(x, y, tam, tam); if self.em(q) { self.d.bola(x + tam / 2.0, y + tam / 2.0, tam / 2.0, self.realce()); } self.d.simbolo(s, a, tam * 0.45, self.t.texto); self.botao(a, q, dica); }
    fn cartao(&self, a: Area, sobre: bool) { self.d.cheio(a, 12.0, if sobre { self.realce() } else { self.t.cartao }); self.d.contorno(a, 12.0, tinta(if self.claro { 0x12000000 } else { 0x12FFFFFF }), 1.0); }
    fn pilula(&mut self, dir: f32, y: f32, t: &str, q: A, vale: bool) -> f32 { let l = self.d.medida(t, 12.0, false).ceil() + 24.0; let a = area(dir - l, y, l, 23.0); let f = if vale { 1.0 } else { 0.4 }; let c = self.circulo(); self.d.cheio(a, 11.5, Tinta { a: c.a * f * if self.em(q) { 0.8 } else { 1.0 }, ..c }); self.d.texto(t, a, 12.0, false, Lado::Meio, Tinta { a: self.t.texto.a * f, ..self.t.texto }); if vale { self.botao(a, q, ""); } a.x }
    fn chave(&mut self, dir: f32, y: f32, sim: bool, vale: bool, q: A) { let a = area(dir - 38.0, y, 38.0, 22.0); peca::chave(self.d, &self.t, a, sim && vale); if vale { self.botao(a, q, ""); } }
    /// Devolve o y do meio da linha do titulo.
    fn titulo(&mut self, t: &str, volta: bool) -> f32 { let mut x = self.x + 6.0; if volta { self.redondo(self.x + 2.0, self.y, 26.0, "\u{E76B}", A::Voltar, tr("Voltar")); x += 26.0; } self.texto(t, area(x, self.y, self.w * 0.7, 26.0), 13.0, true, self.t.texto); self.y += 30.0; self.y - 17.0 }
    fn risco(&mut self) { self.d.linha(self.x + 6.0, self.y + 10.0, self.w - 12.0, tinta(if self.claro { 0x22000000 } else { 0x30FFFFFF })); self.y += 21.0; }
    fn secao(&mut self, t: &str) { self.texto(t, area(self.x + 6.0, self.y, self.w - 12.0, 16.0), 12.0, true, self.t.fraco); self.y += 21.0; }
    fn item(&mut self, t: &str, q: A) { let a = area(self.x, self.y, self.w, 28.0); if self.em(q) { self.d.cheio(a, 8.0, self.realce()); } self.texto(t, area(a.x + 6.0, a.y, a.w - 12.0, a.h), 13.0, false, self.t.texto); self.botao(a, q, ""); self.y += 28.0; }
    /// Uma nota em quantas linhas precisar.
    fn nota(&mut self, t: &str) { if t.is_empty() { return; } for l in self.d.quebrar_em(t, self.w - 12.0, 12.0, 4) { self.texto(&l, area(self.x + 6.0, self.y, self.w - 6.0, 17.0), 12.0, false, self.t.fraco); self.y += 17.0; } self.y += 6.0; }
    /// Circulo, nome, uma segunda linha e um espaco livre na ponta. Devolve a area inteira.
    fn linha(&mut self, s: &str, sim: bool, nome: &str, estado: &str, ponta: f32, q: A) -> Area {
        let w = self.w - 50.0 - ponta;
        let v = if estado.is_empty() { vec![] } else { self.d.quebrar(estado, w, 11.5) };
        let a = area(self.x, self.y, self.w, (18.0 + v.len() as f32 * 16.0 + 10.0).max(32.0));
        if self.em(q) { self.d.cheio(a, 8.0, self.realce()); }
        self.disco(a.x + 6.0, a.y + (a.h - 22.0) / 2.0, 22.0, s, sim);
        let topo = if v.is_empty() { a.y + (a.h - 18.0) / 2.0 } else { a.y + 5.0 };
        self.texto(nome, area(a.x + 38.0, topo, w, 18.0), 13.0, false, self.t.texto);
        for (i, l) in v.iter().enumerate() { self.texto(l, area(a.x + 38.0, topo + 18.0 + i as f32 * 16.0, w + 6.0, 16.0), 11.5, false, self.t.fraco); }
        self.botao(a, q, "");
        self.y += a.h;
        a
    }
    /// Volume no jeito do Mac: capsula grossa com o alto-falante dentro.
    fn grosso(&mut self, a: Area, som: Option<(f32, bool)>, q: A, mudo: A) {
        let (v, m) = som.unwrap_or((0.0, true));
        self.d.cheio(a, a.h / 2.0, self.t.trilho);
        let x = a.x + (a.w - a.h) * v;
        let f = if m { 0.45 } else { 1.0 };
        self.d.cheio(area(a.x, a.y, x - a.x + a.h, a.h), a.h / 2.0, Tinta { a: f, ..tinta(BRANCO) });
        self.d.contorno(area(x + 0.5, a.y + 0.5, a.h - 1.0, a.h - 1.0), a.h / 2.0, tinta(0x38000000), 0.75);
        self.d.simbolo(super::topo::do_som(v, m), area(a.x, a.y, 28.0, a.h), 12.0, tinta(0x90000000));
        if som.is_none() { return; }
        self.botao(a, q, "");
        // Com o volume baixo, a bolinha fica embaixo do alto-falante.
        if m || v > 0.15 { self.botao(area(a.x, a.y, 28.0, a.h), mudo, tr("Tirar ou devolver o som")); }
    }
    fn fino(&mut self, a: Area, v: f32, apagado: bool, q: Option<A>) {
        let (y, x) = (a.y + a.h / 2.0, a.x + 6.0 + (a.w - 12.0) * v.clamp(0.0, 1.0));
        self.d.cheio(area(a.x, y - 2.0, a.w, 4.0), 2.0, self.t.trilho);
        self.d.cheio(area(a.x, y - 2.0, x - a.x, 4.0), 2.0, if apagado { self.t.fraco } else { self.t.destaque });
        self.d.bola(x, y + 0.5, 6.5, tinta(0x30000000)); self.d.bola(x, y, 6.0, tinta(BRANCO));
        if let Some(q) = q { self.botao(a, q, ""); }
    }
    /// Uma lista que rola quando passa de `max`. Devolve ate onde da para rolar.
    fn rolar(&mut self, max: f32, rola: f32, f: &dyn Fn(&mut Folha)) -> f32 {
        let (y, n) = (self.y, self.b.len());
        self.d.cortar(area(0.0, 0.0, 0.0, 0.0), || f(self));
        let alto = self.y - y;
        self.b.truncate(n);
        let ve = alto.min(max);
        let c = area(self.x, y, self.w, ve);
        self.y = y - rola.min(alto - ve);
        self.corte = Some(c);
        // A barra de rolagem fica fora das linhas.
        self.d.cortar(area(c.x - 2.0, c.y, c.w + 10.0, c.h), || f(self));
        self.corte = None;
        if alto > ve { let q = ve / alto; self.d.cheio(area(c.x + c.w + 3.0, y + rola.min(alto - ve) * q, 4.0, ve * q), 2.0, self.t.trilho); }
        self.y = y + ve;
        alto - ve
    }
}
/// Colunas iguais com o vao padrao entre elas.
fn colunas(x: f32, w: f32, n: usize) -> Vec<(f32, f32)> { let l = (w - VAO * (n as f32 - 1.0)) / n as f32; (0..n).map(|i| (x + i as f32 * (l + VAO), l)).collect() }
const VAO: f32 = 10.0;
fn cento(v: f32) -> String { format!("{}%", (v * 100.0).round()) }
fn relogio(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

// ---- A janela ----

struct Painel { qual: Qual, trilha: Vec<Qual>, d: Dados, /** O ponto da barra onde ele se prende, na medida da janela: o canto direito dele ou o meio. */ mon: Monitor, b: Botoes<A>, alto: f32, rola: f32, resta: f32, mandadas: u32, manda: Sender<Ordem>, puxa: Option<A>, pulo: Option<f64>, menu: bool,
    campo: Campo, /** A rede nova que espera a senha. */ pede: Option<String>, sozinha: bool, tentando: Option<String>, falhou: Option<String>, ocupado: Option<GUID>, notas: Vec<(GUID, &'static str)>, mes: (i32, u32), hoje: (i32, u32, u32) }
type Recado = (u32, Box<dyn FnOnce(&mut Painel, Jan)>);
thread_local! { static ABERTO: Cell<Option<(Jan, Q, u32)>> = const { Cell::new(None) }; static RECADOS: RefCell<Vec<Recado>> = const { RefCell::new(vec![]) }; static VEZES: Cell<u32> = const { Cell::new(0) }; }
const RECADO: usize = 1; const PULAR: usize = 3;
/// `de`: de qual abertura veio, para o que chega atrasado nao cair no painel seguinte.
fn com(de: u32, f: impl FnOnce(&mut Painel, Jan) + 'static) { if let Some((j, _, v)) = ABERTO.get() { if v == de && j.viva() { RECADOS.with_borrow_mut(|r| r.push((de, Box::new(f)))); j.avisar(RECADO); } } }
pub fn redesenhar() { if let Some((j, ..)) = ABERTO.get() { if j.viva() { j.redesenhar(); } } }
pub fn aberto() -> Option<Q> { ABERTO.get().filter(|a| a.0.viva()).map(|a| a.1) }
pub fn fechar() { if let Some((j, ..)) = ABERTO.take() { j.fechar(); super::topo::fechou_painel(); } }
/// O mouse esta no painel, ou no vao entre ele e a barra?
pub fn segura(c: POINT, base: i32) -> bool { ABERTO.get().filter(|a| a.0.viva()).is_some_and(|(j, ..)| { let (r, f) = (j.lugar(), (HALO * j.k()) as i32); c.x >= r.left + f && c.x < r.right - f && c.y >= base - 1 && c.y < r.top + ALTO_DE.get() }) }
thread_local! { static ALTO_DE: Cell<i32> = const { Cell::new(0) }; }

fn largura(q: Qual) -> f32 { match q { Qual::Central => 296.0, Qual::Avisos => 320.0, Qual::Musica => 290.0, _ => 288.0 } }
const DENTRO: f32 = 12.0;
fn novo(qual: Qual, mon: Monitor, manda: Sender<Ordem>) -> Painel {
    let t = unsafe { GetLocalTime() };
    let h = (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
    Painel { qual, trilha: vec![], d: Dados::default(), mon, b: Botoes::default(), alto: 0.0, rola: 0.0, resta: 0.0, mandadas: 0, manda, puxa: None, pulo: None, menu: false, campo: Campo::default(), pede: None, sozinha: true, tentando: None, falhou: None, ocupado: None, notas: vec![], mes: (h.0, h.1), hoje: h }
}
/// `x`: o fim do botao na tela, ou o meio dele quando `meio`. `topo`: o fim da barra. Sem `foco`, quem esta digitando segue digitando.
pub fn abrir(qual: Qual, dono: Q, mon: Monitor, x: i32, topo: i32, meio: bool, foco: bool) {
    fechar();
    let (manda, r) = mpsc::channel();
    let k = mon.k;
    // Os paineis de dentro da central tem outra largura: a janela serve ao maior, e o cartao fica preso na ponta.
    let w = largura(qual).max(if qual == Qual::Central { 296.0 } else { 0.0 }) + (DENTRO + HALO) * 2.0;
    let l = (w * k).ceil() as i32;
    let h = (alt(mon.area) as f32 * 0.86) as i32;
    let e = if meio { x - l / 2 } else { x.min(mon.area.right - (8.0 * k) as i32) + (HALO * k) as i32 - l };
    let e = e.max(mon.area.left + ((8.0 - HALO) * k) as i32);
    let t = topo + ((6.0 - HALO) * k) as i32;
    let mut p = novo(qual, mon, manda);
    p.mandar(Ordem::Ler(qual));
    let Ok(j) = peca::abrir(Molde { titulo: "MacBar Painel".into(), onde: RECT { left: e, top: t, right: e + l, bottom: t + h }, k, foco, oculta: false, casa: CASA, ..Default::default() }, p) else { return };
    let n = VEZES.get() + 1; VEZES.set(n);
    ABERTO.set(Some((j, dono, n)));
    ALTO_DE.set(0);
    crate::casa::linha("bar", move || linha(r, n));
    j.pintar_ja();
    j.mostrar(foco);
}

impl Painel {
    fn mandar(&mut self, o: Ordem) { self.mandadas += 1; let _ = self.manda.send(o); }
    fn ir(&mut self, q: Qual) { self.qual = q; self.rola = 0.0; self.pede = None; self.b = Botoes::default(); self.mandar(Ordem::Ler(q)); }
    fn montar(&mut self, f: &mut Folha) { let volta = !self.trilha.is_empty(); let r = match self.qual { Qual::Central => self.central(f), Qual::Som => self.som(f, volta), Qual::Rede => self.rede(f, volta), Qual::Dentes => self.dentes(f, volta), Qual::Avisos => self.avisos(f), Qual::Musica => self.ilha(f) }; self.resta = r; }

    fn central(&self, f: &mut Folha) -> f32 {
        let (d, x, y) = (&self.d, f.x, f.y);
        let c = colunas(x, f.w, 2);
        f.cartao(area(c[0].0, y, c[0].1, 142.0), false);
        let r = d.radios;
        let liga = |s: Option<bool>| if s == Some(true) { tr("Ligado") } else { tr("Desligado") }.to_string();
        let rede = if r.sem_fio == Some(true) && !d.cabo && !d.rede.is_empty() { d.rede.clone() } else { liga(r.sem_fio) };
        let dentes = d.com_quem.clone().filter(|_| r.dentes == Some(true)).unwrap_or_else(|| liga(r.dentes));
        for (i, (s, n, e, v, q, det)) in [("\u{E701}", "Wi-Fi", rede, r.sem_fio, A::SemFio, A::Ir(Qual::Rede)), ("\u{E702}", "Bluetooth", dentes, r.dentes, A::Dentes, A::Ir(Qual::Dentes)), ("\u{E709}", tr("Modo avião"), liga(r.aviao), r.aviao, A::Aviao, A::Aviao)].into_iter().enumerate() {
            let (ly, vale) = (y + 11.0 + i as f32 * 40.0, v.is_some());
            let l = area(c[0].0 + 44.0, ly + 1.0, c[0].1 - 48.0, 38.0);
            if vale && f.em(det) && det != q { f.d.cheio(l, 8.0, f.realce()); }
            f.disco(c[0].0 + 9.0, ly + 5.0, 30.0, s, v == Some(true));
            let cor = |t: Tinta| if vale { t } else { Tinta { a: t.a * 0.4, ..t } };
            f.texto(n, area(l.x + 5.0, ly + 4.0, l.w - 6.0, 17.0), 12.5, true, cor(f.t.texto));
            f.texto(&e, area(l.x + 5.0, ly + 20.0, l.w - 6.0, 15.0), 11.0, false, cor(f.t.fraco));
            if vale { f.botao(l, det, ""); f.botao(area(c[0].0 + 9.0, ly + 5.0, 30.0, 30.0), q, tr("Ligar ou desligar")); }
        }
        let ac = area(c[1].0, y, c[1].1, 66.0);
        let q = A::Abrir("ms-settings:easeofaccess");
        f.cartao(ac, f.em(q)); f.disco(ac.x + 10.0, ac.y + 18.0, 30.0, "\u{E776}", false); f.texto(tr("Acessibilidade"), area(ac.x + 48.0, ac.y, ac.w - 52.0, ac.h), 12.5, true, f.t.texto); f.botao(ac, q, "");
        for ((cx, cw), (s, n, q)) in colunas(c[1].0, c[1].1, 2).into_iter().zip([("\u{EBC6}", tr("Projetar"), A::Win(VK_P.0)), ("\u{EC15}", tr("Transmitir"), A::Win(VK_K.0))]) {
            let a = area(cx, y + 76.0, cw, 66.0);
            f.cartao(a, f.em(q)); f.d.simbolo(s, area(a.x, a.y + 12.0, a.w, 22.0), 18.0, f.t.texto); f.d.texto(n, area(a.x, a.y + 38.0, a.w, 15.0), 10.0, false, Lado::Meio, f.t.texto); f.botao(a, q, "");
        }
        f.y += 142.0 + VAO;
        let alto = |f: &mut Folha, a: Area, s: &str, n: &str, sim: bool, q: A| { f.cartao(a, f.em(q)); f.disco(a.x + a.w / 2.0 - 15.0, a.y + 12.0, 30.0, s, sim); f.d.texto(n, area(a.x + 3.0, a.y + 48.0, a.w - 6.0, 16.0), 11.0, false, Lado::Meio, f.t.texto); f.botao(a, q, ""); };
        for ((cx, cw), (s, n, sim, q)) in colunas(x, f.w, 3).into_iter().zip([("\u{F08C}", tr("Luz noturna"), false, A::Abrir("ms-settings:nightlight")), ("\u{ED1E}", tr("Legendas"), d.legendas, A::Legendas), ("\u{EC0A}", tr("Economia"), d.economia, A::Abrir("ms-settings:powersleep"))]) { let y = f.y; alto(f, area(cx, y, cw, 78.0), s, n, sim, q); }
        f.y += 78.0 + VAO;
        // Os cenarios de telas, com o em uso em azul.
        let n = d.cenas.len();
        let por = if n == 5 || n == 6 { 3 } else { 4 };
        for v in d.cenas.chunks(por) {
            for ((cx, cw), c) in colunas(x, f.w, if n > por { por } else { v.len() }).into_iter().zip(v) {
                let (a, q, sim) = (area(cx, f.y, cw, 78.0), A::Cena(c.id), c.id == d.cena);
                f.cartao(a, f.em(q)); if sim { f.d.cheio(a, 12.0, f.t.destaque); }
                f.d.azulejo(area(a.x + a.w / 2.0 - 15.0, a.y + 12.0, 30.0, 30.0), crate::tv::janela::CORES[c.cor % crate::tv::janela::CORES.len()], crate::tv::janela::ICONES[c.icone % crate::tv::janela::ICONES.len()]);
                f.d.texto(&c.nome, area(a.x + 4.0, a.y + 48.0, a.w - 8.0, 16.0), 11.0, false, Lado::Meio, if sim { tinta(BRANCO) } else { f.t.texto });
                f.botao(a, q, "");
            }
            f.y += 78.0 + VAO;
        }
        let a = area(x, f.y, f.w, 68.0);
        f.cartao(a, false);
        f.texto(tr("Som"), area(a.x + 11.0, a.y + 7.0, 100.0, 18.0), 12.5, true, f.t.texto);
        f.grosso(area(a.x + 10.0, a.y + 34.0, a.w - 54.0, 22.0), d.som, A::Geral, A::MudoGeral);
        f.disco(a.x + a.w - 36.0, a.y + 32.0, 26.0, "\u{E9E9}", false); f.botao(area(a.x + a.w - 36.0, a.y + 32.0, 26.0, 26.0), A::Ir(Qual::Som), tr("Saída e programas"));
        f.y += 68.0 + VAO;
        if let Some(m) = &d.musica {
            let a = area(x, f.y, f.w, 54.0);
            f.cartao(a, false);
            self.capa(f, area(a.x + 10.0, a.y + 7.0, 40.0, 40.0));
            f.texto(&m.titulo, area(a.x + 60.0, a.y + 10.0, a.w - 134.0, 18.0), 12.5, true, f.t.texto);
            f.texto(&m.artista, area(a.x + 60.0, a.y + 27.0, a.w - 134.0, 16.0), 11.0, false, f.t.fraco);
            f.redondo(a.x + a.w - 70.0, a.y + 12.0, 30.0, if m.toca { "\u{E769}" } else { "\u{E768}" }, A::Toca(Toque::Pausa), tr("Tocar ou pausar"));
            f.redondo(a.x + a.w - 38.0, a.y + 12.0, 30.0, "\u{E893}", A::Toca(Toque::Avanca), tr("Próxima"));
            f.y += 54.0 + VAO;
        }
        if let Some((q, t)) = d.bateria { f.texto(&trf(if t { "{0}%, na tomada" } else { "{0}%, na bateria" }, &[&q.to_string()]), area(x + 4.0, f.y, 140.0, 23.0), 12.0, false, f.t.fraco); }
        f.pilula(x + f.w, f.y, tr("Ajustes do Sistema…"), A::Abrir("ms-settings:"), true);
        f.y += 23.0;
        0.0
    }
    fn capa(&self, f: &Folha, a: Area) { match &self.d.capa { Some(i) => icones::redondo(f.d, i, a, 8.0), None => { f.d.cheio(a, 8.0, f.circulo()); f.d.simbolo("\u{E8D6}", a, a.w * 0.4, f.t.fraco); } } }

    fn som(&self, f: &mut Folha, volta: bool) -> f32 {
        let d = &self.d;
        let m = f.titulo(tr("Som"), volta);
        if let Some((v, _)) = d.som { f.d.texto(&cento(v), area(f.x + f.w - 66.0, m - 13.0, 60.0, 26.0), 12.0, false, Lado::Dir, f.t.fraco); }
        f.grosso(area(f.x + 6.0, f.y + 4.0, f.w - 12.0, 22.0), d.som, A::Geral, A::MudoGeral);
        f.y += 28.0; f.risco();
        f.secao(tr("Saída"));
        for (i, s) in d.saidas.iter().enumerate() { let n = s.nome.to_lowercase(); f.linha(if n.contains("fone") || n.contains("head") { "\u{E7F6}" } else { "\u{E7F5}" }, s.atual, &s.nome, "", 0.0, A::Saida(i)); }
        if d.saidas.is_empty() { f.nota(tr("Nenhuma saída de som ligada")); }
        f.risco();
        f.secao(tr("Programas"));
        let r = f.rolar(300.0, self.rola, &|f| {
            if d.programas.is_empty() { f.nota(tr("Nenhum programa com som aberto")); }
            for (i, p) in d.programas.iter().enumerate() {
                let (x, y) = (f.x + 6.0, f.y + 5.0);
                match &p.icone { Some(q) => icones::por(f.d, q, area(x, y + 5.0, 22.0, 22.0), 1.0), None => f.d.simbolo("\u{E7F5}", area(x, y + 5.0, 22.0, 22.0), 16.0, f.t.texto) }
                f.texto(&p.nome, area(x + 32.0, y, f.w - 70.0, 16.0), 12.0, false, f.t.texto);
                let b = area(f.x + f.w - 26.0, y - 2.0, 20.0, 20.0);
                f.d.simbolo(super::topo::do_som(p.nivel, p.mudo), b, 12.0, if f.em(A::MudoDe(i)) { f.t.texto } else { f.t.fraco });
                f.botao(b, A::MudoDe(i), tr("Tirar ou devolver o som"));
                f.fino(area(x + 32.0, y + 18.0, f.w - 44.0, 14.0), p.nivel, p.mudo, Some(A::Programa(i)));
                f.y += 44.0;
            }
        });
        f.risco();
        f.item(tr("Ajustes de Som…"), A::Abrir("ms-settings:sound"));
        f.item(tr("Mixer do Windows…"), A::Abrir("ms-settings:apps-volume"));
        r
    }

    fn rede(&self, f: &mut Folha, volta: bool) -> f32 {
        let d = &self.d;
        let m = f.titulo("Wi-Fi", volta);
        let (dir, liga) = (f.x + f.w - 6.0, d.radios.sem_fio);
        f.chave(dir, m - 11.0, liga == Some(true), liga.is_some(), A::SemFio);
        f.redondo(dir - 72.0, m - 13.0, 26.0, "\u{E72C}", A::Procurar, tr("Procurar redes"));
        f.y -= 6.0; f.risco();
        let desligado = liga == Some(false);
        f.nota(&if desligado { tr("O Wi-Fi está desligado.").into() } else { match d.achou {
            Achou::Lendo => tr("Procurando redes…").into(), Achou::SemPlaca => tr("Este PC não tem uma placa de Wi-Fi.").into(), Achou::Negado => tr("O Windows só mostra as redes com a localização liberada para os programas.").into(), Achou::Parado => tr("O Wi-Fi não respondeu. Tente procurar de novo.").into(),
            Achou::Sim if d.sinais.is_empty() => tr("Procurando redes…").into(), Achou::Sim if d.cabo => trf("Usando a internet pelo cabo: {0}", &[d.rede.as_str()]), Achou::Sim => String::new() } });
        if d.achou == Achou::Negado && !desligado { f.item(tr("Liberar a localização…"), A::Abrir("ms-settings:privacy-location")); }
        let r = f.rolar(400.0, self.rola, &|f| {
            let quantas = d.sinais.iter().filter(|s| s.conhecida()).count();
            for conhecidas in [true, false] {
                let mut primeira = true;
                for (i, s) in d.sinais.iter().enumerate().filter(|s| s.1.conhecida() == conhecidas) {
                    if std::mem::take(&mut primeira) { if !conhecidas && quantas > 0 { f.y += 8.0; } f.secao(if !conhecidas { tr("Outras Redes") } else if quantas > 1 { tr("Redes Conhecidas") } else { tr("Rede Conhecida") }); }
                    self.sinal(f, i, s);
                }
            }
        });
        f.risco();
        f.item(tr("Ajustes de Wi-Fi…"), A::Abrir("ms-settings:network-wifi"));
        r
    }
    fn sinal(&self, f: &mut Folha, i: usize, s: &Sinal) {
        let e = if self.tentando.as_ref() == Some(&s.nome) { tr("Conectando…") } else if self.falhou.as_ref() == Some(&s.nome) { if s.conhecida() { tr("Não conectou. Se a senha mudou, esqueça a rede e tente de novo.") } else { tr("Não conectou. Confira a senha.") } } else if s.ligada { tr("Conectado") } else if s.segura { "" } else { tr("Aberta: outras pessoas podem ver o que você envia") };
        let pede = self.pede.as_ref() == Some(&s.nome);
        if pede { f.cartao(area(f.x, f.y, f.w, 142.0), false); }
        let ponta = if s.segura { 20.0 } else { 0.0 } + if s.conhecida() { 28.0 } else { 0.0 };
        let a = f.linha(match s.barras() { 1 => "\u{E872}", 2 => "\u{E873}", 3 => "\u{E874}", _ => "\u{E701}" }, s.ligada, &s.nome, e, ponta, A::Rede(i));
        let (mut x, meio) = (a.x + a.w - 6.0, a.y + a.h / 2.0);
        if s.conhecida() { x -= 24.0; f.redondo(x, meio - 12.0, 24.0, "\u{E712}", A::Mais(i), tr("Opções")); x -= 4.0; }
        if s.segura { f.d.simbolo("\u{E72E}", area(x - 16.0, meio - 8.0, 16.0, 16.0), 11.0, f.t.texto); }
        if !pede { return; }
        let (x, w) = (f.x + 10.0, f.w - 20.0);
        let c = area(x, f.y + 2.0, w, 28.0);
        f.d.cheio(c, 7.0, f.t.cartao); f.d.contorno(c, 7.0, f.t.destaque, 1.5);
        let n = self.campo.texto().chars().count();
        if n == 0 { f.texto(tr("Senha da rede"), area(c.x + 9.0, c.y, c.w - 18.0, c.h), 13.0, false, f.t.fraco); }
        f.d.cortar(area(c.x + 8.0, c.y, c.w - 16.0, c.h), || {
            let anda = (self.campo.cursor as f32 * 9.0 - (c.w - 20.0)).max(0.0);
            for i in 0..n { f.d.bola(c.x + 13.0 + i as f32 * 9.0 - anda, c.y + 14.0, 3.0, f.t.texto); }
            f.d.cheio(area(c.x + 8.5 + self.campo.cursor as f32 * 9.0 - anda, c.y + 6.0, 1.5, 16.0), 0.0, f.t.texto);
        });
        f.botao(c, A::Senha, "");
        f.texto(tr("Conectar automaticamente"), area(x, f.y + 38.0, w - 50.0, 22.0), 12.0, false, f.t.texto);
        f.chave(x + w, f.y + 38.0, self.sozinha, true, A::Sozinha);
        let e = f.pilula(x + w, f.y + 72.0, tr("Conectar"), A::Entrar, (8..=64).contains(&self.campo.texto().len()));
        f.pilula(e - 6.0, f.y + 72.0, tr("Cancelar"), A::Cancelar, true);
        f.y += 114.0;
    }

    fn dentes(&self, f: &mut Folha, volta: bool) -> f32 {
        let (d, liga) = (&self.d, self.d.radios.dentes);
        let m = f.titulo("Bluetooth", volta);
        f.chave(f.x + f.w - 6.0, m - 11.0, liga == Some(true), liga.is_some(), A::Dentes);
        f.y -= 6.0; f.risco();
        f.secao(match liga { None => if d.radios == Radios::default() { tr("Procurando…") } else { tr("Este PC não tem Bluetooth") }, Some(false) => tr("O Bluetooth está desligado"), _ => if d.pareados.is_empty() { tr("Nenhum dispositivo pareado") } else { tr("Dispositivos") } });
        let r = f.rolar(380.0, self.rola, &|f| for (i, p) in d.pareados.iter().enumerate() {
            let e = if self.ocupado == Some(p.id) { if p.ligado { tr("Desconectando…") } else { tr("Conectando…") } } else if let Some(n) = self.notas.iter().find(|n| n.0 == p.id) { n.1 } else if p.ligado { tr("Conectado") } else { "" };
            // Desligado, o Windows ainda guarda a ultima carga, que ja nao vale.
            let carga = p.bateria.filter(|_| p.ligado);
            let a = f.linha(p.simbolo, p.ligado, &p.nome, e, if carga.is_some() { 38.0 } else { 0.0 }, A::Par(i));
            if let Some(c) = carga { f.d.texto(&format!("{c}%"), area(a.x + a.w - 46.0, a.y, 40.0, a.h), 11.0, false, Lado::Dir, f.t.fraco); }
        });
        f.risco();
        f.item(tr("Adicionar Dispositivo…"), A::Abrir("ms-settings:bluetooth"));
        r
    }

    fn avisos(&self, f: &mut Folha) -> f32 {
        let m = f.titulo(tr("Central de Notificações"), false);
        let dir = f.x + f.w - 2.0;
        f.redondo(dir - 28.0, m - 14.0, 28.0, "\u{E713}", A::Abrir("ms-settings:notifications"), tr("Configurações de notificação"));
        let v = match &self.d.avisos { Some(Some(v)) => &v[..], _ => &[] };
        if !v.is_empty() { f.pilula(dir - 34.0, m - 11.5, tr("Limpar tudo"), A::Limpar, true); }
        let mut r = 0.0;
        match &self.d.avisos {
            None => { f.y += 14.0; f.d.texto(tr("Lendo os avisos…"), area(f.x, f.y, f.w, 18.0), 13.0, false, Lado::Meio, f.t.fraco); f.y += 32.0; }
            Some(None) => { f.nota(tr("O Windows não liberou a leitura das notificações.")); f.item(tr("Liberar nas configurações…"), A::Abrir("ms-settings:privacy-notifications")); }
            Some(Some(v)) if v.is_empty() => { f.y += 14.0; f.d.texto(tr("Nenhuma notificação nova"), area(f.x, f.y, f.w, 18.0), 13.0, false, Lado::Meio, f.t.fraco); f.y += 32.0; }
            Some(Some(v)) => {
                // Cabe junto com o calendario na altura da tela.
                let max = 420.0f32.min(alt(self.mon.area) as f32 / self.mon.k * 0.86 - 400.0).max(120.0);
                r = f.rolar(max, self.rola, &|f| for (g, nome) in grupos(v) {
                    f.texto(&nome, area(f.x + 6.0, f.y + 4.0, f.w - 50.0, 24.0), 12.0, true, f.t.fraco);
                    f.redondo(f.x + f.w - 28.0, f.y + 4.0, 24.0, "\u{E8BB}", A::LimparDe(g[0]), tr("Limpar os deste programa"));
                    f.y += 30.0;
                    for i in g { self.aviso(f, i, &v[i]); }
                });
            }
        }
        f.y += 8.0;
        self.calendario(f);
        r
    }
    fn aviso(&self, f: &mut Folha, i: usize, a: &Aviso) {
        let corpo: Vec<String> = f.d.quebrar_em(&a.corpo, f.w - 82.0, 12.0, 4).into_iter().filter(|l| !l.is_empty()).collect();
        let c = area(f.x, f.y, f.w, (22.0 + corpo.len() as f32 * 16.0).max(34.0) + 14.0);
        f.cartao(c, f.em(A::Aviso(i)));
        let y = c.y + (c.h - 32.0) / 2.0;
        match &a.icone { Some(q) => icones::por(f.d, q, area(c.x + 10.0, y, 32.0, 32.0), 1.0), None => f.d.simbolo("\u{EA8F}", area(c.x + 10.0, y, 32.0, 32.0), 24.0, f.t.texto) }
        let topo = c.y + (c.h - 19.0 - corpo.len() as f32 * 16.0) / 2.0;
        let ha = avisos::faz(crate::files::pasta::agora() as i64, a.quando);
        let l = f.d.medida(&ha, 11.0, false).ceil() + 2.0;
        f.texto(&a.titulo, area(c.x + 52.0, topo, c.w - 90.0 - l, 19.0), 13.0, true, f.t.texto);
        f.d.texto(&ha, area(c.x + c.w - 32.0 - l, topo, l, 19.0), 11.0, false, Lado::Dir, f.t.fraco);
        for (n, t) in corpo.iter().enumerate() { f.texto(t, area(c.x + 52.0, topo + 19.0 + n as f32 * 16.0, c.w - 80.0, 16.0), 12.0, false, f.t.fraco); }
        f.botao(c, A::Aviso(i), "");
        f.redondo(c.x + c.w - 27.0, c.y + 5.0, 22.0, "\u{E8BB}", A::Tirar(i), tr("Limpar"));
        f.y += c.h + 6.0;
    }
    fn calendario(&self, f: &mut Folha) {
        let c = area(f.x, f.y, f.w, 256.0);
        f.cartao(c, false);
        let t = area(c.x + 9.0, c.y + 7.0, 170.0, 28.0);
        if f.em(A::Hoje) { f.d.cheio(t, 8.0, f.realce()); }
        f.texto(&trf("{1} de {0}", &[&self.mes.0.to_string(), tr(avisos::MESES[self.mes.1 as usize - 1])]), area(t.x + 6.0, t.y, t.w - 6.0, t.h), 13.0, true, f.t.texto);
        f.botao(t, A::Hoje, tr("Voltar para hoje"));
        f.redondo(c.x + c.w - 65.0, t.y, 28.0, "\u{E70E}", A::Mes(-1), tr("Mês anterior"));
        f.redondo(c.x + c.w - 37.0, t.y, 28.0, "\u{E70D}", A::Mes(1), tr("Próximo mês"));
        let l = (c.w - 18.0) / 7.0;
        let casa = |i: usize, n: usize| area(c.x + 9.0 + i as f32 * l, c.y + 38.0 + n as f32 * 30.0, l, 28.0);
        for (i, t) in tr("D S T Q Q S S").split(' ').enumerate() { f.d.texto(t, casa(i, 0), 12.0, false, Lado::Meio, f.t.fraco); }
        for (i, (dia, deste)) in avisos::casas(self.mes).into_iter().enumerate() {
            let a = casa(i % 7, i / 7 + 1);
            let hoje = deste && (self.mes.0, self.mes.1, dia) == self.hoje;
            if hoje { f.d.bola(a.x + a.w / 2.0, a.y + 14.0, 14.0, f.t.destaque); }
            f.d.texto(&dia.to_string(), a, 12.0, hoje, Lado::Meio, if hoje { tinta(BRANCO) } else if deste { f.t.texto } else { f.t.fraco });
        }
        f.y += c.h;
    }

    /// Tudo o que esta na ilha agora, um embaixo do outro.
    fn ilha(&self, f: &mut Folha) -> f32 {
        let (conta, mic) = (super::timer::agora(), super::topo::mic());
        let mut ja = self.d.musica.is_some() && ajustes::sim("BarMedia");
        if ja || conta.is_none() && mic.is_none() { ja = true; self.musica(f); }
        let laranja = tinta(if f.claro { 0xFFA84800 } else { 0xFFFF9F0A });
        if let Some(c) = conta {
            if std::mem::replace(&mut ja, true) { f.risco(); }
            let (x, y) = (f.x + 4.0, f.y);
            f.d.simbolo("\u{E916}", area(x, y, 28.0, 48.0), 20.0, laranja);
            f.texto(&if c.pausado() { trf("{0} · Pausado", &[c.nome()]) } else { c.nome().into() }, area(x + 40.0, y + 2.0, f.w - 120.0, 16.0), 11.5, false, f.t.fraco);
            f.texto(&super::timer::escrito(c.falta()), area(x + 40.0, y + 17.0, f.w - 120.0, 30.0), 22.0, true, f.t.texto);
            f.redondo(f.x + f.w - 70.0, y + 8.0, 32.0, if c.pausado() { "\u{E768}" } else { "\u{E769}" }, A::Pausa, tr("Pausar ou continuar o timer"));
            f.redondo(f.x + f.w - 36.0, y + 8.0, 32.0, "\u{E711}", A::Cancela, tr("Cancelar o timer"));
            f.y += 48.0;
        }
        if let Some(m) = mic {
            if ja { f.risco(); }
            let (x, y) = (f.x + 4.0, f.y);
            match &m.icone { Some(i) => icones::por(f.d, i, area(x, y + 4.0, 28.0, 28.0), 1.0), None => f.d.simbolo("\u{E720}", area(x, y + 4.0, 28.0, 28.0), 20.0, f.t.texto) }
            f.texto(&m.nome, area(x + 40.0, y, f.w - 80.0, 19.0), 13.0, true, f.t.texto);
            f.texto(tr("Usando o microfone"), area(x + 40.0, y + 18.0, f.w - 80.0, 16.0), 11.5, false, f.t.fraco);
            f.d.simbolo("\u{E720}", area(f.x + f.w - 32.0, y, 24.0, 36.0), 14.0, laranja);
            f.y += 36.0;
        }
        0.0
    }
    fn musica(&self, f: &mut Folha) -> f32 {
        let Some(m) = &self.d.musica else { f.y += 12.0; f.d.texto(tr("Nada tocando"), area(f.x, f.y, f.w, 18.0), 13.0, false, Lado::Meio, f.t.fraco); f.y += 30.0; return 0.0 };
        let c = area(f.x + 4.0, f.y + 2.0, 56.0, 56.0);
        self.capa(f, c);
        if let Some(i) = &self.d.fonte { icones::por(f.d, i, area(c.x + 40.0, c.y + 40.0, 22.0, 22.0), 1.0); }
        f.texto(&m.titulo, area(c.x + 70.0, c.y + 10.0, f.w - 78.0, 19.0), 13.0, true, f.t.texto);
        f.texto(&m.artista, area(c.x + 70.0, c.y + 29.0, f.w - 78.0, 17.0), 11.5, false, f.t.fraco);
        f.botao(area(f.x, f.y, f.w, 62.0), A::Fonte, tr("Abrir o programa"));
        f.y += 68.0;
        if let Some(t) = &self.d.tempo {
            let p = self.pulo.unwrap_or(t.em).clamp(0.0, t.total);
            f.fino(area(f.x + 4.0, f.y, f.w - 8.0, 14.0), (p / t.total) as f32, false, t.pula.then_some(A::Pular));
            f.texto(&relogio(p), area(f.x + 4.0, f.y + 15.0, 80.0, 14.0), 10.5, false, f.t.fraco);
            f.d.texto(&format!("-{}", relogio(t.total - p)), area(f.x + f.w - 84.0, f.y + 15.0, 80.0, 14.0), 10.5, false, Lado::Dir, f.t.fraco);
            f.y += 32.0;
        }
        let x = f.x + f.w / 2.0;
        for (n, (s, q, d)) in [("\u{E892}", Toque::Volta, tr("Anterior")), (if m.toca { "\u{E769}" } else { "\u{E768}" }, Toque::Pausa, tr("Tocar ou pausar")), ("\u{E893}", Toque::Avanca, tr("Próxima"))].into_iter().enumerate() { let y = f.y; f.redondo(x - 60.0 + n as f32 * 44.0, y, 32.0, s, A::Toca(q), d); }
        f.y += 34.0;
        0.0
    }

    // ---- O que os cliques fazem ----

    fn deslizar(&mut self, a: A, x: f32) {
        let Some(l) = self.b.onde(a) else { return };
        let v = if a == A::Geral { (x - l.x - l.h / 2.0) / (l.w - l.h) } else { (x - l.x - 6.0) / (l.w - 12.0) }.clamp(0.0, 1.0);
        match a {
            A::Geral => { self.d.som = Some((v, false)); self.mandar(Ordem::Geral(v)); }
            A::Programa(i) => if let Some(p) = self.d.programas.get_mut(i) { p.nivel = v; if v > 0.0 { p.mudo = false; } let e = p.exe.clone(); self.mandar(Ordem::Programa(e, v)); },
            A::Pular => if let Some(t) = &self.d.tempo { self.pulo = Some(v as f64 * t.total); },
            _ => {}
        }
    }
    fn conectar(&mut self, i: usize, senha: String) {
        let Some(s) = self.d.sinais.get(i).cloned() else { return };
        self.pede = None; self.falhou = None; self.tentando = Some(s.nome.clone()); self.campo.por("");
        // Rede aberta nao volta sozinha: ela pode ser imitada.
        let (sozinha, de) = (self.sozinha && !senha.is_empty(), VEZES.get());
        crate::casco::em_outra_linha(move || { let ok = redes::ligar_rede(&s, &senha, sozinha); super::entregar(Box::new(move || com(de, move |p, j| { p.tentando = None; p.falhou = (!ok).then_some(s.nome); p.mandar(Ordem::Ler(p.qual)); j.redesenhar(); }))); });
    }
    /// Um clique conecta; so pede algo quando a rede e nova e tem senha.
    fn escolher(&mut self, i: usize) {
        let Some(s) = self.d.sinais.get(i).cloned() else { return };
        if s.ligada || self.tentando.is_some() { return; }
        if !s.conhecida() && !s.simples() { return self.sair_para(A::Abrir("ms-availablenetworks:")); }
        self.falhou = None;
        if s.conhecida() || !s.pede_senha() { self.conectar(i, String::new()); } else { self.pede = Some(s.nome); self.campo.por(""); }
    }
    fn ligar_par(&mut self, i: usize) {
        let Some(p) = self.d.pareados.get(i).cloned().filter(|_| self.ocupado.is_none()) else { return };
        self.ocupado = Some(p.id); self.notas.retain(|n| n.0 != p.id);
        let de = VEZES.get();
        crate::casco::em_outra_linha(move || {
            let quer = !p.ligado;
            let pediu = som::ligar_fone(p.id, quer);
            let mut foi = false;
            for _ in 0..12 { if !pediu || foi { break; } std::thread::sleep(Duration::from_secs(1)); foi = redes::pareados().iter().any(|x| x.id == p.id && x.ligado == quer); }
            // Teclados, mouses e controles se ligam sozinhos: o Windows so aceita este pedido para som.
            let nota = match (pediu, foi, quer) { (false, _, true) => Some(tr("Ligue o aparelho para ele se conectar")), (false, _, false) => Some(tr("Desligue o aparelho para desconectar")), (_, false, true) => Some(tr("Não conectou. Ele está ligado e por perto?")), (_, false, false) => Some(tr("Não desconectou")), _ => None };
            super::entregar(Box::new(move || com(de, move |q, j| { q.ocupado = None; if let Some(n) = nota { q.notas.push((p.id, n)); } q.mandar(Ordem::Ler(q.qual)); j.redesenhar(); })));
        });
    }
    fn sair_para(&mut self, a: A) { peca::adiar(move || { fechar(); match a { A::Abrir(e) => crate::casco::abrir(e), A::Win(t) => super::com_win(VIRTUAL_KEY(t)), A::Cena(i) => crate::casa::pedir_tv(crate::tv::janela::Pedido::Ir(i)), _ => {} } }); }
    fn tirar(&mut self, quais: impl Fn(&Aviso) -> bool) { let Some(Some(v)) = &mut self.d.avisos else { return }; let ids = v.iter().filter(|a| quais(a)).map(|a| a.id).collect(); v.retain(|a| !quais(a)); self.mandar(Ordem::Tirar(ids)); }
    fn fazer(&mut self, a: A, j: Jan) {
        match a {
            A::Voltar => if let Some(q) = self.trilha.pop() { self.ir(q); },
            A::Ir(q) => { self.trilha.push(self.qual); self.ir(q); }
            A::Abrir(_) | A::Win(_) | A::Cena(_) => self.sair_para(a),
            A::SemFio => { let s = self.d.radios.sem_fio != Some(true); self.d.radios.sem_fio = Some(s); self.pede = None; self.mandar(Ordem::SemFio(s)); }
            A::Dentes => { let s = self.d.radios.dentes != Some(true); self.d.radios.dentes = Some(s); self.mandar(Ordem::Dentes(s)); }
            A::Aviao => { let s = self.d.radios.aviao != Some(true); self.d.radios.aviao = Some(s); self.mandar(Ordem::Aviao(s)); }
            A::Legendas => { let v = legendas(); if v.is_empty() { self.sair_para(A::Abrir("LiveCaptions.exe")); } else { for n in v { programas::encerrar(n); } self.d.legendas = false; } }
            A::MudoGeral => { if let Some(s) = &mut self.d.som { s.1 = !s.1; } self.mandar(Ordem::MudoGeral); }
            A::MudoDe(i) => if let Some(p) = self.d.programas.get_mut(i) { p.mudo = !p.mudo; let (e, m) = (p.exe.clone(), p.mudo); self.mandar(Ordem::Mudo(e, m)); },
            A::Saida(i) => if let Some(s) = self.d.saidas.get(i) { let id = s.id.clone(); for (n, s) in self.d.saidas.iter_mut().enumerate() { s.atual = n == i; } self.mandar(Ordem::Saida(id)); },
            A::Procurar => self.mandar(Ordem::Procurar),
            A::Rede(i) => self.escolher(i),
            A::Mais(i) => self.opcoes(i),
            A::Sozinha => self.sozinha = !self.sozinha,
            A::Cancelar => { self.pede = None; self.campo.por(""); }
            A::Entrar => { let s = self.campo.texto(); if (8..=64).contains(&s.len()) { if let Some(i) = self.d.sinais.iter().position(|x| Some(&x.nome) == self.pede.as_ref()) { self.conectar(i, s); } } }
            A::Par(i) => self.ligar_par(i),
            A::Limpar => self.tirar(|_| true),
            A::LimparDe(i) => if let Some(Some(v)) = &self.d.avisos { if let Some(a) = v.get(i).map(|a| (a.app.clone(), a.nome.clone())) { self.tirar(|x| (&x.app, &x.nome) == (&a.0, &a.1)); } },
            A::Tirar(i) => if let Some(Some(v)) = &self.d.avisos { if let Some(id) = v.get(i).map(|a| a.id) { self.tirar(|x| x.id == id); } },
            // O Windows so deixa abrir o programa, nao o ponto exato do aviso.
            A::Aviso(i) => if let Some(Some(v)) = &self.d.avisos { if let Some((id, app)) = v.get(i).map(|a| (a.id, a.app.clone())).filter(|a| !a.1.is_empty()) { self.tirar(|x| x.id == id); peca::adiar(move || { fechar(); programas::abrir(&app); }); } },
            A::Mes(n) => self.mes = avisos::andar(self.mes, n),
            A::Hoje => self.mes = (self.hoje.0, self.hoje.1),
            A::Toca(t) => { if let (Toque::Pausa, Some(m)) = (t, &mut self.d.musica) { m.toca = !m.toca; } self.mandar(Ordem::Toca(t)); }
            A::Fonte => if let Some(m) = self.d.musica.clone() { peca::adiar(move || { super::topo::dispensar(); fechar(); super::topo::abrir_fonte(m.fonte, m.titulo); }); },
            A::Pausa => peca::adiar(super::timer::pausar), A::Cancela => peca::adiar(super::timer::cancelar),
            A::Geral | A::Programa(_) | A::Pular | A::Senha => {}
        }
        j.redesenhar();
    }
    fn opcoes(&mut self, i: usize) {
        let Some(s) = self.d.sinais.get(i).cloned() else { return };
        self.menu = true;
        let de = VEZES.get();
        peca::adiar(move || {
            let l = |d, t: &str, n| -> Item { item(desenhos::de(d), t, false, Fazer::Escolha(n)) };
            let r = menu(vec![if s.ligada { l("close", tr("Desconectar"), 0) } else { l("wifi", tr("Conectar"), 1) }, l("info", tr("Propriedades…"), 2), risco(), l("trash", tr("Esquecer Esta Rede"), 3)]);
            com(de, move |p, j| { p.menu = false; peca::adiar(move || if j.viva() { j.mostrar(true); }); match r { Some(0) => p.mandar(Ordem::Desligar), Some(1) => p.escolher(i), Some(2) => p.sair_para(A::Abrir("ms-settings:network-wifi")), Some(3) => p.mandar(Ordem::Esquecer(s.perfil)), _ => {} } j.redesenhar(); });
        });
    }
    fn tecla(&mut self, k: VIRTUAL_KEY, j: Jan) {
        if self.pede.is_some() {
            let (ctrl, shift, _) = peca::teclas();
            // A senha entra, mas nao sai daqui.
            if ctrl && (k == VK_C || k == VK_X) { return; }
            match self.campo.tecla(k, ctrl, shift) { Fez::Enter => self.fazer(A::Entrar, j), Fez::Esc => self.fazer(A::Cancelar, j), _ => j.redesenhar() }
            return;
        }
        if k == VK_ESCAPE { if self.trilha.is_empty() { peca::adiar(fechar); } else { self.fazer(A::Voltar, j); } }
    }
}
/// Os avisos por programa, na ordem do mais novo de cada um: as posicoes e o nome.
fn grupos(v: &[Aviso]) -> Vec<(Vec<usize>, String)> {
    let mut g: Vec<(Vec<usize>, String)> = vec![];
    for (i, a) in v.iter().enumerate() { match g.iter_mut().find(|x| v[x.0[0]].app == a.app && x.1 == a.nome) { Some(x) => x.0.push(i), None => g.push((vec![i], a.nome.clone())) } }
    g
}
impl Peca for Painel {
    fn pintar(&mut self, d: &Tela, w: f32, _: f32) {
        let (t, claro, l) = (ajustes::tema(), ajustes::claro(), largura(self.qual));
        // Preso na ponta direita; o da musica, no meio, tem a largura da janela.
        let c = area(w - HALO - DENTRO * 2.0 - l, HALO, l + DENTRO * 2.0, 0.0);
        let folha = |sobre| Folha { d, t, claro, x: c.x + DENTRO, w: l, y: c.y + DENTRO, b: vec![], sobre, corte: None };
        let mut f = folha(None);
        d.cortar(area(0.0, 0.0, 0.0, 0.0), || self.montar(&mut f));
        self.alto = f.y + DENTRO - c.y;
        self.rola = self.rola.clamp(0.0, self.resta);
        ALTO_DE.set(((HALO + self.alto) * self.mon.k) as i32);
        super::fundo(d, area(c.x, c.y, c.w, self.alto), 18.0);
        let mut f = folha(self.b.sobre);
        self.montar(&mut f);
        self.b.v = f.b;
    }
    fn dica(&self) -> Option<(String, Area)> { if self.puxa.is_some() || self.menu { None } else { self.b.dica() } }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => { if let Some(a) = self.puxa { self.deslizar(a, x); j.redesenhar(); } else if self.b.mover(x, y) { j.redesenhar(); } }
            E::Saiu => if self.b.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => match self.b.descer(x, y) { Some(a @ (A::Geral | A::Programa(_) | A::Pular)) => { self.puxa = Some(a); self.deslizar(a, x); j.redesenhar(); } _ => {} },
            E::Sobe(x, y) => {
                if self.puxa.take() == Some(A::Pular) { if let (Some(s), Some(t)) = (self.pulo, &mut self.d.tempo) { t.em = s; self.mandar(Ordem::Pular(s)); j.tempo(PULAR, 900); } }
                if let Some(a) = self.b.subir(x, y) { self.fazer(a, j); }
            }
            E::Roda(n, x, y) => {
                match self.b.em(x, y) {
                    Some(A::Geral | A::MudoGeral) => if let Some((v, _)) = self.d.som { let v = (v + n * 0.02).clamp(0.0, 1.0); self.d.som = Some((v, false)); self.mandar(Ordem::Geral(v)); },
                    Some(A::Mes(_) | A::Hoje) => self.mes = avisos::andar(self.mes, if n > 0.0 { -1 } else { 1 }),
                    _ => self.rola = (self.rola - n * 60.0).clamp(0.0, self.resta),
                }
                j.redesenhar();
            }
            E::Tecla(k) => self.tecla(k, j),
            E::Letra(c) => if self.pede.is_some() && self.campo.letra(c) != Fez::Nada { j.redesenhar(); },
            E::Tempo(RECADO) => { let n = ABERTO.get().map_or(0, |a| a.2); for (de, f) in RECADOS.take() { if de == n { f(self, j); } } }
            E::Tempo(PULAR) => { j.parar(PULAR); self.pulo = None; j.redesenhar(); }
            // Um menu nosso tambem tira o foco.
            E::Foco(false) => if !self.menu { peca::adiar(fechar); },
            E::Tema => j.redesenhar(),
            E::Cru(WM_DESTROY, ..) => RECADOS.set(vec![]),
            _ => return false,
        }
        true
    }
}

/// Com dados inventados: nada e lido nem mudado.
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    let mon = Monitor { h: 0, area: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, livre: RECT::default(), k: 1.0 };
    let (manda, _r) = mpsc::channel();
    let icone = |chave: &str| icones::ler(chave, "", 64);
    let (exp, bloco) = (icone(&programas::explorer()), icone("C:\\Windows\\System32\\notepad.exe"));
    let agora = crate::files::pasta::agora() as i64;
    let av = |id, nome: &str, titulo: &str, corpo: &str, min: i64, i: &Option<Arc<Icone>>| Aviso { id, app: nome.into(), nome: nome.into(), titulo: titulo.into(), corpo: corpo.into(), quando: agora - min * 600_000_000, icone: i.clone() };
    let si = |nome: &str, forca, segura, perfil: &str, ligada| Sinal { nome: nome.into(), forca, segura, jeito: 7, perfil: perfil.into(), ligada, ..Default::default() };
    let pa = |n: u128, nome: &str, ligado, simbolo, bateria| Pareado { nome: nome.into(), id: GUID::from_u128(n), ligado, simbolo, bateria };
    let pr = |nome: &str, nivel, mudo, i: &Option<Arc<Icone>>| Programa { exe: nome.into(), nome: nome.into(), icone: i.clone(), nivel, mudo };
    let dados = || Dados {
        som: Some((0.57, false)), saidas: vec![Saida { id: "a".into(), nome: "Alto-falantes (Realtek)".into(), atual: true }, Saida { id: "b".into(), nome: "Fones de ouvido (Um nome de aparelho bem comprido)".into(), atual: false }],
        programas: vec![pr("Navegador", 1.0, false, &exp), pr("Jogo", 0.4, true, &bloco), pr("Sons do sistema", 0.7, false, &None)], radios: Radios { sem_fio: Some(true), dentes: Some(true), aviao: Some(false) }, rede: "Minha casa".into(), cabo: false, com_quem: None, achou: Achou::Sim,
        sinais: vec![si("Minha casa", 90, true, "Minha casa", true), si("Vizinho", 60, true, "", false), si("Praça", 20, false, "", false)], pareados: vec![pa(1, "Fone", true, "\u{E7F6}", Some(80)), pa(2, "Controle", false, "\u{E7FC}", None), pa(3, "Teclado", false, "\u{E92E}", None)],
        avisos: Some(Some(vec![av(1, "Mensagens", "Alguém", "Uma mensagem de duas linhas, comprida o bastante para precisar quebrar no meio do cartão, e ainda continuar por mais uma linha inteira até acabar", 3, &exp), av(2, "Calendário", "Reunião", "", 130, &bloco), av(3, "Mensagens", "Outra pessoa", "Oi", 45, &exp)])),
        musica: Some(Musica { titulo: "Uma música de nome comprido".into(), artista: "Alguém".into(), toca: true, fonte: String::new() }), fonte: exp.clone(), tempo: Some(Tempo { em: 83.0, total: 245.0, pula: true }), bateria: Some((63, true)), economia: false, legendas: true,
        cenas: (0..4).map(|i| Cena { id: i, nome: ["Trabalho", "Game", "TV", "Tudo"][i as usize].into(), icone: i as usize, cor: i as usize }).collect(), cena: 1, ..Default::default() };
    let fundo = if tom == "claro" { 0xFFBCD3E8 } else { 0xFF27405A };
    for (nome, q) in [("central", Qual::Central), ("som", Qual::Som), ("rede", Qual::Rede), ("dentes", Qual::Dentes), ("avisos", Qual::Avisos), ("musica", Qual::Musica)] {
        let mut p = novo(q, mon, manda.clone());
        p.d = dados(); p.mes = (2026, 12); p.hoje = (2026, 12, 31);
        if q == Qual::Rede { p.trilha.push(Qual::Central); p.pede = Some("Vizinho".into()); p.campo.por("12345678"); p.b.sobre = Some(A::Rede(2)); }
        if q == Qual::Dentes { p.notas.push((GUID::from_u128(2), "Ligue o aparelho para ele se conectar")); }
        let w = largura(q) + (DENTRO + HALO) * 2.0;
        peca::foto(&format!("{destino}\\painel-{nome}-{tom}.bmp"), &mut p, w, match q { Qual::Musica => 220.0, Qual::Dentes => 330.0, _ => 640.0 }, k, fundo)?;
    }
    super::timer::de_mentira(true);
    let mut p = novo(Qual::Musica, mon, manda.clone()); p.d = dados();
    peca::foto(&format!("{destino}\\painel-timer-{tom}.bmp"), &mut p, largura(Qual::Musica) + (DENTRO + HALO) * 2.0, 290.0, k, fundo)?;
    super::timer::de_mentira(false);
    let mut p = novo(Qual::Rede, mon, manda);
    p.d.radios = Radios { sem_fio: Some(false), dentes: None, aviao: Some(true) };
    peca::foto(&format!("{destino}\\painel-vazio-{tom}.bmp"), &mut p, 360.0, 220.0, k, fundo)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn junta_os_avisos_por_programa() {
        let a = |id, app: &str| Aviso { id, app: app.into(), nome: app.into(), titulo: String::new(), corpo: String::new(), quando: 0, icone: None };
        assert_eq!(grupos(&[a(1, "x"), a(2, "y"), a(3, "x")]), [(vec![0, 2], "x".to_string()), (vec![1], "y".to_string())]);
    }
    #[test] fn escritas() { assert_eq!((relogio(83.9), relogio(3725.0), relogio(-1.0), cento(0.574)), ("1:23".into(), "1:02:05".into(), "0:00".into(), "57%".into())); let c = colunas(10.0, 296.0, 2); assert_eq!((c[0], c[1]), ((10.0, 143.0), (163.0, 143.0))); }
}
