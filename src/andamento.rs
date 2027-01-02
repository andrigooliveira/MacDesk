//! A janela de copiar, mover e apagar: o andamento, com pausa, e as perguntas. So aparece se demorar ou se houver o que perguntar.
use crate::idioma::{tr, trf};
use crate::ajustes::{TESTE, tema_claro};
use crate::casco;
use crate::info::{curto, data, quantos};
use crate::itens::LIXEIRA;
use crate::janela::{COPIAR, INFO, LAPIS, LIXO_CHEIO, LIXO_VAZIO, PASTA, DESFAZER};
use crate::menu::{HALO, entregar_desenho, moldura};
use crate::obra::*;
use crate::tela::*;
use std::os::windows::fs::MetadataExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const LARGURA: f32 = 448.0;
const BORDA: f32 = 20.0;
const PERGUNTA: u32 = WM_APP + 1;
const FIM: u32 = WM_APP + 2;
const MOSTRAR: usize = 1;
const ANDAR: usize = 2;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
const VERMELHO: Tinta = tinta(0xFFE0383E);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Toque { Fechar, Pausar, Todos, Dizer(Resposta) }
struct Lado2 { nome: &'static str, tamanho: String, quando: String, novo: bool, fig: Option<ID2D1Bitmap> }
struct Conversa { p: Pergunta, todos: bool, lados: Vec<Lado2>, conta: String }
struct Vista { tela: Tela, claro: bool, icone: &'static str, titulo: String, apaga: bool, elo: Elo, conversa: Option<Conversa>, sobre: Option<Toque> }
struct Janela { h: isize, v: Vista, k: f32, alto: i32, resposta: Option<Sender<Dito>>, limpar: bool }

static ATIVAS: AtomicIsize = AtomicIsize::new(0);
static FEITOS: Mutex<Vec<Feito>> = Mutex::new(vec![]);
/// O nome do que o Ctrl+Z desfaria agora.
pub fn a_desfazer() -> Option<&'static str> { FEITOS.lock().unwrap().last().map(|f| f.como.nome()) }
pub fn desfazer() -> bool { let f = FEITOS.lock().unwrap().pop(); f.map(|f| unsafe { comecar(Obra::Desfazer(f), vec![], false) }).is_some() }

fn alca(h: isize) -> HWND { HWND(h as *mut _) }
unsafe fn dela<'a>(h: HWND) -> Option<&'a mut Janela> { unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Janela).as_mut() } }
fn aspas(c: &str) -> String { trf("“{0}”", &[&nome(c)]) }
/// A pasta de destino, com o nome que o Windows mostra.
fn a_pasta(c: &str) -> String { casco::nome_de(c).map_or_else(|| aspas(c), |n| trf("“{0}”", &[&n])) }

/// Quem mexe nos arquivos e outra linha; esta janela so mostra e responde. `limpar`: esquece o que foi recortado quando der certo.
pub unsafe fn comecar(obra: Obra, caminhos: Vec<String>, limpar: bool) -> isize {
    unsafe {
        let Ok(eu) = GetModuleHandleW(None) else { return 0 };
        let classe: PCWSTR = if TESTE.load(SeqCst) { w!("MacDesk.Andamento.Teste") } else { w!("MacDesk.Andamento") };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: classe, ..Default::default() });
        let m = crate::snap::tomada::principal();
        let k = m.k;
        let l = ((LARGURA + HALO * 2.0) * k).ceil() as i32;
        let passo = (ATIVAS.load(SeqCst) % 6) as i32 * (30.0 * k) as i32;
        // Nasce com 10 de altura, ja no meio, e cresce em volta dele ao desenhar.
        let (x, y) = crate::snap::tomada::no_meio(m.livre, l, 10, passo);
        let Ok(tela) = Tela::nova(true) else { return 0 };
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_LAYERED, classe, w!("MacDesk"), WS_POPUP | WS_SYSMENU, x, y, l, 10, None, None, Some(eu.into()), None) else { return 0 };
        let (icone, titulo) = titulo(&obra, &caminhos);
        let elo = Elo::default();
        let v = Vista { tela, claro: tema_claro(), icone, titulo, apaga: matches!(obra, Obra::Lixeira | Obra::Apagar | Obra::DeVez(_)), elo: elo.clone(), conversa: None, sobre: None };
        SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(Box::new(Janela { h: h.0 as isize, v, k, alto: 0, resposta: None, limpar })) as isize);
        ATIVAS.fetch_add(1, SeqCst);
        SetTimer(Some(h), MOSTRAR, 500, None);
        let h = h.0 as isize;
        casco::em_outra_linha(move || {
            let mut perguntar = |p: Pergunta| -> Dito {
                let (manda, recebe) = channel();
                let b = Box::into_raw(Box::new((p, manda)));
                if PostMessageW(Some(alca(h)), PERGUNTA, WPARAM(0), LPARAM(b as isize)).is_err() { drop(Box::from_raw(b)); return (Resposta::Cancelar, false); }
                recebe.recv().unwrap_or((Resposta::Cancelar, false))
            };
            let f = executar(obra, caminhos, &elo, &mut perguntar);
            let b = Box::into_raw(Box::new(f));
            if PostMessageW(Some(alca(h)), FIM, WPARAM(0), LPARAM(b as isize)).is_err() { drop(Box::from_raw(b)); }
        });
        h
    }
}
/// Atende as mensagens ate esta terminar (ou todas, com 0). Quem arrastou de um compactado apaga a copia dele assim que o soltar volta.
pub unsafe fn esperar(h: isize) {
    unsafe {
        let mut m = MSG::default();
        while if h == 0 { ATIVAS.load(SeqCst) > 0 } else { IsWindow(Some(alca(h))).as_bool() } {
            if !GetMessageW(&mut m, None, 0, 0).as_bool() { if h != 0 { PostQuitMessage(m.wParam.0 as i32); return; } continue; }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
fn titulo(o: &Obra, c: &[String]) -> (&'static str, String) {
    let quem = if let [um] = c { aspas(um) } else { quantos(c.len() as u64, tr("{0} item"), tr("{0} itens")) };
    match o {
        Obra::Copiar(p) => (COPIAR, trf("Copiando {0} para {1}", &[&quem, &a_pasta(p)])),
        Obra::Mover(p) => (PASTA, trf("Movendo {0} para {1}", &[&quem, &a_pasta(p)])),
        Obra::Lixeira => (LIXO_CHEIO, trf("Movendo {0} para a Lixeira", &[&quem])),
        Obra::Apagar => (LIXO_VAZIO, trf("Apagando {0}", &[&quem])),
        Obra::Renomear(_) => (LAPIS, trf("Renomeando {0}", &[&quem])),
        Obra::Esvaziar => (LIXO_CHEIO, tr("Esvaziando a Lixeira").into()),
        Obra::DeVez(n) => (LIXO_VAZIO, trf("Apagando {0}", &[&if let [um] = &n[..] { aspas(um) } else { quantos(n.len() as u64, tr("{0} item"), tr("{0} itens")) }])),
        Obra::Desfazer(f) => (DESFAZER, trf("Desfazendo {0}", &[f.como.nome()])),
    }
}

impl Conversa {
    fn nova(p: Pergunta, d: &Tela) -> Conversa {
        let (mut lados, mut conta) = (vec![], String::new());
        match &p {
            Pergunta::Existe { la, chega, .. } => {
                let m = [la, chega].map(|c| std::fs::symlink_metadata(c).ok());
                let t = [0, 1].map(|n| m[n].as_ref().map_or(0, |m| m.last_write_time()));
                for (n, nome) in [tr("Já está aqui"), tr("Chegando")].into_iter().enumerate() {
                    let c = [la, chega][n];
                    let tamanho = m[n].as_ref().map_or(String::new(), |m| if m.is_dir() { tr("Pasta").into() } else { curto(m.len()) });
                    let nuvem = m[n].as_ref().is_some_and(|m| m.file_attributes() & 0x441000 != 0);
                    let fig = if nuvem { None } else { casco::miniatura(c, 96) }.and_then(|(w, h, p)| d.imagem(w, h, &p));
                    lados.push(Lado2 { nome, tamanho, quando: data(t[n]).unwrap_or_default(), novo: t[n] > t[1 - n], fig });
                }
            }
            Pergunta::ApagarDeVez { quais } if quais[0] == LIXEIRA => {
                let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
                let _ = unsafe { SHQueryRecycleBinW(None, &mut i) };
                conta = trf("{0}, {1}. Não dá para desfazer.", &[&quantos(i.i64NumItems as u64, tr("{0} item"), tr("{0} itens")), &curto(i.i64Size as u64)]);
            }
            _ => {}
        }
        Conversa { p, todos: false, lados, conta }
    }
    /// Titulo, explicacao e botoes; o ultimo e o principal, do Enter.
    fn falas(&self, apaga: bool) -> (String, String, Vec<(&'static str, Resposta)>) {
        use Resposta::*;
        match &self.p {
            Pergunta::Existe { la, pastas: true, .. } => (trf("Já existe uma pasta {0} aqui", &[&aspas(la)]), tr("Juntar põe tudo numa só e pergunta antes de substituir algum arquivo.").into(), vec![(tr("Pular"), Pular), (tr("Manter as duas"), Dois), (tr("Juntar"), Trocar)]),
            Pergunta::Existe { la, troca: true, .. } => (trf("Já existe {0} aqui", &[&aspas(la)]), tr("Substituir apaga de vez o que já está aqui.").into(), vec![(tr("Pular"), Pular), (tr("Substituir"), Trocar), (tr("Manter os dois"), Dois)]),
            Pergunta::Existe { la, .. } => (trf("Já existe {0} aqui", &[&aspas(la)]), tr("Um é pasta e o outro é arquivo: só dá para manter os dois.").into(), vec![(tr("Pular"), Pular), (tr("Manter os dois"), Dois)]),
            Pergunta::ApagarDeVez { quais } => (if quais[0] == LIXEIRA { tr("Esvaziar a Lixeira?").into() } else if let [um] = &quais[..] { trf("Apagar {0} de vez?", &[&aspas(um)]) } else { trf("Apagar {0} itens de vez?", &[&quais.len().to_string()]) }, if quais[0] == LIXEIRA { self.conta.clone() } else { tr("Não vai para a Lixeira e não dá para desfazer.").into() }, vec![(tr("Cancelar"), Cancelar), (if quais[0] == LIXEIRA { tr("Esvaziar") } else { tr("Apagar") }, Sim)]),
            Pergunta::TirarDaLixeira { quais } => (if let [um] = &quais[..] { trf("Apagar {0} de vez?", &[&aspas(um)]) } else { trf("Apagar {0} itens de vez?", &[&quais.len().to_string()]) }, tr("Sai da Lixeira e não dá para desfazer.").into(), vec![(tr("Cancelar"), Cancelar), (tr("Apagar de vez"), Sim)]),
            Pergunta::SemLixeira { qual } => (trf("{0} não cabe na Lixeira", &[&aspas(qual)]), tr("Se continuar, ele é apagado de vez, sem volta.").into(), vec![(tr("Cancelar"), Cancelar), (tr("Apagar de vez"), Sim), (tr("Pular este"), Pular)]),
            Pergunta::Falhas(f) => { let mut b = vec![(tr("Fechar"), Cancelar)]; if apaga || f.iter().any(|f| f.de_novo()) { b.push((tr("Tentar de novo"), Sim)); } (trf("Não deu certo com {0}", &[&quantos(f.len() as u64, tr("{0} item"), tr("{0} itens"))]), String::new(), b) }
        }
    }
    fn perigo(&self, r: Resposta) -> bool { matches!((&self.p, r), (Pergunta::ApagarDeVez { .. } | Pergunta::TirarDaLixeira { .. } | Pergunta::SemLixeira { .. }, Resposta::Sim)) }
}
fn tempo(s: f32) -> String { if s < 8.0 { tr("falta pouco").into() } else if s < 55.0 { trf("faltam uns {0} segundos", &[&(((s / 5.0).ceil() * 5.0) as u32).to_string()]) } else if s < 5400.0 { let m = (s / 60.0).round().max(1.0) as u32; trf(if m == 1 { "falta {0} minuto" } else { "faltam uns {0} minutos" }, &[&m.to_string()]) } else { trf("faltam umas {0} horas", &[&((s / 3600.0).round().max(2.0) as u32).to_string()]) } }

/// Mede e, se `pinta`, desenha. Devolve onde se pode tocar e a altura.
fn montar(v: &Vista, alto: f32, pinta: bool) -> (Vec<(Area, Toque)>, f32) {
    let (d, t) = (&v.tela, tema(v.claro));
    let mut r = vec![];
    let cartao = tinta(if v.claro { 0xB0FFFFFF } else { 0x12FFFFFF });
    if pinta { moldura(d, LARGURA + HALO * 2.0, alto, v.claro); }
    let (x, w) = (HALO + BORDA, LARGURA - BORDA * 2.0);
    let em = |q: Toque| v.sobre == Some(q);
    let botao = |r: &mut Vec<(Area, Toque)>, dir: &mut f32, y: f32, texto: &str, cor: Option<Tinta>, q: Toque| {
        let a = d.medida(texto, 13.0, false).ceil() + 32.0;
        let b = area(*dir - a, y, a, 32.0);
        if pinta { d.cheio(b, 9.0, cor.unwrap_or(t.sobre)); if em(q) { d.cheio(b, 9.0, if cor.is_some() { tinta(0x30FFFFFF) } else { t.sobre }); } d.texto(texto, b, 13.0, false, Lado::Meio, if cor.is_some() { BRANCO } else { t.texto }); }
        r.push((b, q));
        *dir -= a + 8.0;
    };
    let (titulo, fala, botoes) = match &v.conversa { Some(c) => c.falas(v.apaga), None => (v.titulo.clone(), String::new(), vec![]) };
    let icone = match &v.conversa { Some(Conversa { p: Pergunta::Falhas(_), .. }) => INFO, _ => v.icone };
    let mut y = HALO + 20.0;
    let tx = x + 54.0;
    let tw = w - 54.0;
    let linhas = if d.medida(&titulo, 15.0, true) <= tw { vec![titulo] } else { d.quebrar(&titulo, tw / 1.06, 15.0) };
    if pinta { d.colorido(icone, area(x, y, 40.0, 40.0)); }
    let mut ty = if linhas.len() == 1 && v.conversa.is_some() && fala.is_empty() { y + 10.0 } else { y };
    for l in &linhas { if pinta { d.texto(l, area(tx, ty, tw, 20.0), 15.0, true, Lado::Esq, t.texto); } ty += 20.0; }
    if let Some(c) = &v.conversa {
        if !fala.is_empty() { for l in d.quebrar(&fala, tw, 12.5) { if pinta { d.texto(&l, area(tx, ty + 2.0, tw, 17.0), 12.5, false, Lado::Esq, t.fraco); } ty += 17.0; } }
        y = ty.max(y + 40.0) + 16.0;
        if !c.lados.is_empty() {
            let cw = (w - 10.0) / 2.0;
            for (i, l) in c.lados.iter().enumerate() {
                let a = area(x + i as f32 * (cw + 10.0), y, cw, 80.0);
                if pinta {
                    d.cheio(a, 10.0, cartao);
                    let q = area(a.x + 10.0, a.y + 18.0, 44.0, 44.0);
                    if let Some(b) = &l.fig { let s = unsafe { b.GetSize() }; let k = (q.w / s.width).min(q.h / s.height); d.por(b, area(q.x + (q.w - s.width * k) / 2.0, q.y + (q.h - s.height * k) / 2.0, s.width * k, s.height * k), 1.0); }
                    let (bx, bw) = (a.x + 64.0, a.w - 72.0);
                    d.texto(l.nome, area(bx, a.y + 9.0, bw, 18.0), 12.5, true, Lado::Esq, t.texto);
                    d.texto(&if l.novo { trf("{0} · mais novo", &[&l.tamanho]) } else { l.tamanho.clone() }, area(bx, a.y + 27.0, bw, 17.0), 11.5, false, Lado::Esq, if l.novo { t.destaque } else { t.fraco });
                    // O dia em uma linha e a hora na outra.
                    let (dia, hora) = l.quando.rsplit_once(", ").unwrap_or((&l.quando, ""));
                    d.texto(dia, area(bx, a.y + 43.0, bw, 16.0), 11.0, false, Lado::Esq, t.fraco);
                    d.texto(hora, area(bx, a.y + 58.0, bw, 16.0), 11.0, false, Lado::Esq, t.fraco);
                }
            }
            y += 92.0;
        }
        if let Pergunta::Falhas(f) = &c.p {
            let n = f.len().min(5);
            let h = n as f32 * 42.0 + if f.len() > n { 26.0 } else { 0.0 };
            if pinta {
                d.cheio(area(x, y, w, h), 10.0, cartao);
                for (i, f) in f.iter().take(n).enumerate() {
                    let ly = y + i as f32 * 42.0;
                    if i > 0 { d.linha(x + 12.0, ly, w - 24.0, t.sobre); }
                    d.texto(&nome(&f.de), area(x + 12.0, ly + 5.0, w - 24.0, 17.0), 12.5, false, Lado::Esq, t.texto);
                    d.texto(&f.motivo, area(x + 12.0, ly + 21.0, w - 24.0, 16.0), 11.5, false, Lado::Esq, t.fraco);
                }
                if f.len() > n { d.texto(&trf("e mais {0}", &[&(f.len() - n).to_string()]), area(x + 12.0, y + n as f32 * 42.0, w - 24.0, 24.0), 11.5, false, Lado::Esq, t.fraco); }
            }
            y += h + 14.0;
        }
        if matches!(c.p, Pergunta::Existe { outros: true, .. }) {
            let a = area(x, y, w, 30.0);
            if pinta {
                let p = area(a.x, a.y + 5.0, 36.0, 20.0);
                d.cheio(p, 10.0, if c.todos { t.destaque } else { tinta(if v.claro { 0x30000000 } else { 0x40FFFFFF }) });
                if em(Toque::Todos) { d.contorno(p, 10.0, t.fraco, 1.0); }
                d.bola(p.x + if c.todos { 26.0 } else { 10.0 }, p.y + 10.0, 8.0, BRANCO);
                d.texto(tr("Fazer o mesmo com os próximos"), area(a.x + 46.0, a.y, a.w - 46.0, a.h), 12.5, false, Lado::Esq, t.texto);
            }
            r.push((a, Toque::Todos));
            y += 40.0;
        }
        let mut dir = x + w;
        let n = botoes.len();
        for (i, (texto, q)) in botoes.into_iter().enumerate().rev() { botao(&mut r, &mut dir, y, texto, if c.perigo(q) { Some(VERMELHO) } else if i + 1 == n { Some(t.destaque) } else { None }, Toque::Dizer(q)); }
        return (r, y + 32.0 + BORDA + HALO);
    }
    let e = v.elo.lock().unwrap();
    if pinta { d.texto(if e.cancelado { tr("Cancelando…") } else if e.nome.is_empty() { tr("Preparando…") } else { &e.nome }, area(tx, ty + 1.0, tw, 17.0), 12.0, false, Lado::Esq, t.fraco); }
    y = (ty + 18.0).max(y + 40.0) + 16.0;
    let f = if e.pontos.1 > 0 { (e.pontos.0 as f32 / e.pontos.1 as f32).clamp(0.0, 1.0) } else { 0.0 };
    if pinta {
        d.cheio(area(x, y, w, 6.0), 3.0, tinta(if v.claro { 0x20000000 } else { 0x28FFFFFF }));
        if f > 0.0 { d.cheio(area(x, y, (w * f).max(6.0), 6.0), 3.0, if e.pausado { t.fraco } else { t.destaque }); }
        let mut p = vec![];
        if e.bytes.1 > 0 && !v.apaga { p.push(trf("{0} de {1}", &[&curto(e.bytes.0.min(e.bytes.1)), &curto(e.bytes.1)])); }
        if e.itens.1 > 1 { p.push(trf("{0} de {1} itens", &[&e.itens.0.min(e.itens.1).to_string(), &e.itens.1.to_string()])); }
        if e.pausado { p.push(tr("pausado").into()); } else if let Some(s) = e.desde.map(|d| d.elapsed().as_secs_f32()).filter(|s| *s > 2.0 && f > 0.02) { p.push(tempo(s * (1.0 - f) / f)); }
        d.texto(&p.join(" · "), area(x, y + 12.0, w, 18.0), 12.0, false, Lado::Esq, t.fraco);
    }
    y += 42.0;
    let mut dir = x + w;
    if !e.cancelado { botao(&mut r, &mut dir, y, tr("Cancelar"), None, Toque::Fechar); botao(&mut r, &mut dir, y, if e.pausado { tr("Continuar") } else { tr("Pausar") }, None, Toque::Pausar); }
    (r, y + 32.0 + BORDA + HALO)
}

unsafe fn pintar(i: &mut Janela) {
    unsafe {
        let a = montar(&i.v, 0.0, false).1;
        let (w, alto) = (((LARGURA + HALO * 2.0) * i.k).ceil() as i32, (a * i.k).ceil() as i32);
        let mut onde = None;
        // Uma pergunta ou uma lista de falhas muda a altura: o meio fica onde esta.
        if alto != i.alto {
            let (mut r, t, halo) = (RECT::default(), crate::info::livre(alca(i.h)), (HALO * i.k) as i32);
            let _ = GetWindowRect(alca(i.h), &mut r);
            onde = Some(POINT { x: r.left, y: crate::snap::tomada::crescer(r, alto, RECT { top: t.top - halo, bottom: t.bottom + halo, ..t }) });
            i.alto = alto;
        }
        entregar_desenho(alca(i.h), &i.v.tela, w, alto, i.k, onde, || { montar(&i.v, a, true); });
    }
}
fn achar(i: &Janela, l: LPARAM) -> Option<Toque> { let (x, y) = ((l.0 as i16) as f32 / i.k, ((l.0 >> 16) as i16) as f32 / i.k); montar(&i.v, 0.0, false).0.into_iter().find(|a| a.0.tem(x, y)).map(|a| a.1) }
unsafe fn tocar(i: &mut Janela, q: Toque) {
    unsafe {
        match q {
            // Fechar uma pergunta e desistir; fechar o andamento e cancelar.
            Toque::Fechar | Toque::Dizer(_) if i.v.conversa.is_some() => {
                let todos = i.v.conversa.take().is_some_and(|c| c.todos);
                let r = if let Toque::Dizer(r) = q { r } else { Resposta::Cancelar };
                if let Some(s) = i.resposta.take() { let _ = s.send((r, todos)); }
                i.v.sobre = None;
                SetTimer(Some(alca(i.h)), ANDAR, 100, None);
            }
            Toque::Fechar => { let mut e = i.v.elo.lock().unwrap(); e.cancelado = true; e.pausado = false; }
            Toque::Pausar => { let mut e = i.v.elo.lock().unwrap(); e.pausado = !e.pausado; e.desde = None; }
            Toque::Todos => if let Some(c) = &mut i.v.conversa { c.todos = !c.todos; },
            Toque::Dizer(_) => {}
        }
        pintar(i);
    }
}
unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(i) = dela(h) else { return DefWindowProcW(h, m, w, l) };
        match m {
            PERGUNTA => {
                let (p, s) = *Box::from_raw(l.0 as *mut (Pergunta, Sender<Dito>));
                let _ = (KillTimer(Some(h), MOSTRAR), KillTimer(Some(h), ANDAR));
                i.v.conversa = Some(Conversa::nova(p, &i.v.tela));
                (i.resposta, i.v.sobre) = (Some(s), None);
                pintar(i);
                let _ = ShowWindow(h, SW_SHOW);
                let _ = SetForegroundWindow(h);
            }
            FIM => {
                let f = *Box::from_raw(l.0 as *mut Option<Feito>);
                if let Some(f) = f {
                    if i.limpar { let _ = windows::Win32::System::Ole::OleSetClipboard(None); }
                    let mut v = FEITOS.lock().unwrap();
                    v.push(f);
                    if v.len() > 30 { v.remove(0); }
                }
                let _ = DestroyWindow(h);
            }
            WM_TIMER if w.0 == MOSTRAR => { let _ = KillTimer(Some(h), MOSTRAR); pintar(i); let _ = ShowWindow(h, SW_SHOWNOACTIVATE); SetTimer(Some(h), ANDAR, 100, None); }
            WM_TIMER if w.0 == ANDAR => pintar(i),
            WM_MOUSEMOVE => {
                let q = achar(i, l);
                if q != i.v.sobre { i.v.sobre = q; pintar(i); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => if i.v.sobre.take().is_some() { pintar(i); },
            WM_LBUTTONDOWN => if achar(i, l).is_none() { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); },
            WM_LBUTTONUP => if let Some(q) = achar(i, l) { tocar(i, q); },
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => tocar(i, Toque::Fechar),
                // A tecla que ficou apertada do pedido nao responde a pergunta.
                VK_RETURN | VK_SPACE if l.0 & 0x4000_0000 == 0 => { let q = i.v.sobre.or_else(|| i.v.conversa.as_ref().and_then(|c| c.falas(i.v.apaga).2.last().map(|b| Toque::Dizer(b.1)))); if let Some(q) = q { tocar(i, q); } }
                t @ (VK_TAB | VK_LEFT | VK_RIGHT) => {
                    let mut v = montar(&i.v, 0.0, false).0;
                    // Da esquerda para a direita, como se ve.
                    v.sort_by(|a, b| (a.0.y, a.0.x).partial_cmp(&(b.0.y, b.0.x)).unwrap());
                    if v.is_empty() { return LRESULT(0); }
                    let atras = t == VK_LEFT || (t == VK_TAB && GetKeyState(VK_SHIFT.0 as i32) < 0);
                    let n = v.iter().position(|a| Some(a.1) == i.v.sobre);
                    let n = match n { None => if atras { v.len() - 1 } else { 0 }, Some(n) => (n + if atras { v.len() - 1 } else { 1 }) % v.len() };
                    i.v.sobre = Some(v[n].1);
                    pintar(i);
                }
                _ => {}
            },
            WM_DPICHANGED => { i.k = (w.0 & 0xFFFF) as f32 / 96.0; pintar(i); }
            WM_CLOSE => tocar(i, Toque::Fechar),
            WM_NCDESTROY => { SetWindowLongPtrW(h, GWLP_USERDATA, 0); drop(Box::from_raw(i as *mut Janela)); ATIVAS.fetch_sub(1, SeqCst); if ATIVAS.load(SeqCst) == 0 { let _ = PostMessageW(None, WM_NULL, WPARAM(0), LPARAM(0)); } }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// Para as fotos: o andamento e cada pergunta.
pub fn fotos(destino: &str, a: &str, b: &str) -> windows::core::Result<()> {
    let falhas = Falha::de_mentira(&[(a, tr("Está aberto em outro programa")), (b, tr("Sem permissão"))]);
    let casos: Vec<(Obra, Option<Pergunta>)> = vec![(Obra::Copiar(r"C:\Windows".into()), None),
        (Obra::Copiar(String::new()), Some(Pergunta::Existe { la: a.into(), chega: b.into(), pastas: false, troca: true, outros: true })),
        (Obra::Mover(String::new()), Some(Pergunta::Existe { la: r"C:\Windows".into(), chega: r"C:\Users".into(), pastas: true, troca: true, outros: false })),
        (Obra::Apagar, Some(Pergunta::ApagarDeVez { quais: vec![a.into()] })), (Obra::Esvaziar, Some(Pergunta::ApagarDeVez { quais: vec![LIXEIRA.into()] })),
        (Obra::Lixeira, Some(Pergunta::SemLixeira { qual: a.into() })), (Obra::Lixeira, Some(Pergunta::Falhas(falhas)))];
    for (n, (o, p)) in casos.into_iter().enumerate() {
        let tela = Tela::nova(true)?;
        let (icone, titulo) = titulo(&o, &[a.into(), b.into(), a.into()]);
        let elo = Elo::default();
        { let mut e = elo.lock().unwrap(); (e.nome, e.pontos, e.bytes, e.itens) = (nome(a), (40, 100), (1_700_000_000, 4_200_000_000), (34, 120)); e.desde = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(60)); }
        let conversa = p.map(|p| Conversa::nova(p, &tela));
        let v = Vista { claro: n % 3 == 2, icone, titulo, apaga: matches!(o, Obra::Lixeira | Obra::Apagar), elo, conversa, sobre: None, tela };
        let (w, h) = (LARGURA + HALO * 2.0, montar(&v, 0.0, false).1);
        foto_bmp(&format!("{destino}/andamento-{n}.bmp"), (w * 1.4) as i32, (h * 1.4) as i32, |dc, a, b| { let _ = v.tela.pintar(dc, a, b, 1.4, tinta(0xFF5B7C99), || { montar(&v, h, true); }); })?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::time::{Duration, Instant};
    fn bombear(ate: impl Fn() -> bool) -> bool { let t = Instant::now(); let mut m = MSG::default(); while t.elapsed() < Duration::from_secs(8) { unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } if ate() { return true; } std::thread::sleep(Duration::from_millis(10)); } false }
    #[test] fn pela_janela() {
        TESTE.store(true, SeqCst);
        let b = std::env::temp_dir().join(format!("MacDesk-andamento-{}", std::process::id()));
        let (a, d) = (b.join("a"), b.join("d"));
        for p in [&a, &d] { std::fs::create_dir_all(p).unwrap(); }
        unsafe {
            windows::Win32::System::Ole::OleInitialize(None).unwrap();
            // Demorada: aparece sozinha, pausa e cancela pelos botoes.
            let c: Vec<String> = (0..4).map(|n| { let p = a.join(format!("{n}.bin")); std::fs::File::create(&p).unwrap().set_len(200 << 20).unwrap(); p.display().to_string() }).collect();
            let h = comecar(Obra::Copiar(d.display().to_string()), c, false);
            let i = || dela(alca(h));
            tocar(i().unwrap(), Toque::Pausar);
            assert!(bombear(|| IsWindowVisible(alca(h)).as_bool()), "nao apareceu");
            assert!(i().unwrap().v.elo.lock().unwrap().pausado);
            tocar(i().unwrap(), Toque::Fechar);
            assert!(bombear(|| i().is_none()), "nao fechou");
            assert!(std::fs::read_dir(&d).unwrap().count() < 4);
            // Com pergunta: Enter escolhe o que nao perde nada.
            for p in [&a, &d] { std::fs::write(p.join("x.txt"), p.display().to_string()).unwrap(); }
            let h = comecar(Obra::Copiar(d.display().to_string()), vec![a.join("x.txt").display().to_string()], false);
            let i = || dela(alca(h));
            assert!(bombear(|| i().is_some_and(|i| i.v.conversa.is_some())));
            // Tecla que ja vinha apertada nao vale.
            mensagens(alca(h), WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0x4000_0000));
            assert!(i().unwrap().v.conversa.is_some());
            mensagens(alca(h), WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
            assert!(bombear(|| i().is_none()));
            assert_eq!(std::fs::read_to_string(d.join("x.txt")).unwrap(), d.display().to_string());
            assert_eq!(std::fs::read_to_string(d.join("x (2).txt")).unwrap(), a.display().to_string());
        }
        std::fs::remove_dir_all(&b).unwrap();
    }
}
