//! Do atalho ate o resultado: a janela anfitria, o icone perto do relogio, e o caminho de cada captura.
use super::ajustes::{self, num, sim, txt};
use super::galeria::{self, Tiro};
use super::gravador::Gravacao;
use super::icones::*;
use super::imagem::{Copia, Imagem, copiar, copiar_pronto, preparar};
use super::paineis::{self, avisar};
use super::peca::*;
use super::rolagem::{self, Rolagem};
use super::tomada::{self, Monitor, alt, cruzar};
use super::veu::{self, Escolha, Pega, Sessao};
use super::{atalhos, leitor, som};
use crate::ajustes::TESTE;
use crate::idioma::tr;
use crate::janela::Fazer;
use crate::menu::{item, risco};
use crate::tela::{area, tinta};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Jeito { Area, Janela, Tela, Barra, Gravar, Rolar, Texto, Repetir }
/// O que se pede de fora.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido { Mostrar, Fundo, Recorte, Ajustes, /** Escolhe o que gravar; durante uma gravacao, termina. */ Gravar }
struct App { anfitria: Jan, sessao: Option<Rc<RefCell<Sessao>>>, gravacao: Option<Arc<Gravacao>>, ocupado: bool, ultima: Option<(RECT, Monitor)>, inicial: Option<Jan>, saiu: Option<Instant>, saindo: u32, vermelho: isize }
thread_local! { static APP: RefCell<App> = const { RefCell::new(App { anfitria: Jan(0), sessao: None, gravacao: None, ocupado: false, ultima: None, inicial: None, saiu: None, saindo: 0, vermelho: 0 }) }; }
fn com<T>(f: impl FnOnce(&mut App) -> T) -> T { APP.with_borrow_mut(f) }
fn ocupar(sim: bool) { com(|a| a.ocupado = sim); }
fn linha(f: impl FnOnce() + Send + 'static) { crate::casa::linha("snap", move || { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } f(); }); }
fn falhou(m: Monitor, porque: &str) { avisar(ATENCAO, tr("Não deu certo"), porque, Some(m)); }

// ---- Os jeitos de capturar ----

/// O atalho de novo durante a escolha a cancela; durante a gravacao, o de gravar encerra.
pub fn rodar(j: Jeito) {
    if let Some(g) = com(|a| a.gravacao.clone()) { if matches!(j, Jeito::Gravar | Jeito::Barra) { g.terminar(); } if !matches!(j, Jeito::Area | Jeito::Janela | Jeito::Tela | Jeito::Repetir) { return; } }
    if let Some(s) = com(|a| a.sessao.clone()) { s.borrow_mut().acabar(None); return; }
    if com(|a| a.ocupado) { return; }
    let pega = match j {
        Jeito::Tela => { let m = tomada::sob_o_mouse(); return direto(m.area, m); }
        Jeito::Repetir if let Some((r, m)) = com(|a| a.ultima) => return direto(r, m),
        Jeito::Janela => Pega::Janela, Jeito::Gravar => Pega::GravarArea, Jeito::Texto => Pega::Texto, Jeito::Rolar => Pega::Rolar,
        _ => Pega::Area,
    };
    let s = veu::abrir(pega, matches!(j, Jeito::Barra | Jeito::Gravar), Box::new(|e| { com(|a| a.sessao = None); if let Some(e) = e { tomar(e); } }));
    com(|a| a.sessao = s);
}
/// Do menu ou da tela inicial: espera os dois sumirem antes de congelar a tela.
pub fn depois(j: Jeito) { com(|a| a.anfitria).tempo(100 + j as usize, 180); }
fn esperar(m: Monitor, f: impl FnOnce(bool) + 'static) {
    let s = num("Delay") as u32;
    if s == 0 { return f(false); }
    ocupar(true);
    paineis::contar(m, s, Box::new(move || { ocupar(false); f(true); }));
}
fn direto(r: RECT, m: Monitor) { esperar(m, move |_| match tomada::pegar(r, sim("Cursor")) { Some(i) => entregar(Arc::new(i), m), None => falhou(m, tr("O Windows não entregou a imagem da tela.")) }); }
/// O que foi escolhido vira captura, texto ou gravacao.
fn tomar(e: Escolha) {
    let (m, a) = (e.mon, e.area);
    let corte = |r: RECT| e.foto.recortar(r.left - m.area.left, r.top - m.area.top, r.right - r.left, r.bottom - r.top);
    match e.pega {
        Pega::Texto => {
            let i = corte(a);
            linha(move || { let t = leitor::ler(&i); na_linha(move || match t {
                None => avisar(ATENCAO, tr("O Windows não tem o leitor de texto do seu idioma"), tr("Ele vem com o pacote de idioma, nas Configurações do Windows."), Some(m)),
                Some(t) if t.is_empty() => avisar(LER, tr("Nenhum texto encontrado"), "", Some(m)),
                Some(t) => if copiar(apoio(), Copia::Texto(&t)) { avisar(CERTO, tr("Texto copiado"), &t.chars().take(200).collect::<String>(), Some(m)); } else { ocupada(m); },
            }); });
        }
        Pega::Rolar => {
            if alt(a) < 60 { return avisar(ROLAR, tr("Escolha uma área mais alta para rolar"), "", Some(m)); }
            let r = Arc::new(Rolagem::default());
            let (c, f) = (paineis::contorno(a, m.k, false), paineis::faixa_de_rolar(r.clone(), a, m));
            ocupar(true);
            linha(move || { let i = rolagem::rodar(a, m, &r); na_linha(move || { c.fechar(); f.fechar(); ocupar(false); match i { Some(i) => entregar(Arc::new(i), m), None => falhou(m, tr("O Windows não entregou a imagem da tela.")) } }); });
        }
        Pega::GravarTela | Pega::GravarArea => gravar(a, m),
        Pega::Janela => {
            let Some(j) = e.janela.clone() else { return };
            let reserva = corte(cruzar(j.area, m.area));
            esperar(m, move |esperou| linha(move || {
                let limpa = tomada::pegar_janela(j.h);
                let cantos = limpa.is_some();
                let i = limpa.or_else(|| if esperou { tomada::pegar(cruzar(j.area, m.area), false) } else { None }).unwrap_or(reserva);
                let i = if j.cheia { i } else { tomada::vestir(&i, m.k, cantos, sim("WindowShadow")) };
                na_linha(move || entregar(Arc::new(i), m));
            }));
        }
        Pega::Tela | Pega::Area => {
            com(|x| x.ultima = Some((a, m)));
            let i = corte(a);
            // Sem espera nem cursor, vale a foto congelada: e exatamente o que a pessoa viu.
            esperar(m, move |esperou| entregar(Arc::new(if esperou || sim("Cursor") { tomada::pegar(a, sim("Cursor")).unwrap_or(i) } else { i }), m));
        }
    }
}
fn ocupada(m: Monitor) { avisar(ATENCAO, tr("Outro programa está usando a área de transferência"), "", Some(m)); }
/// Copia, guarda, faz o som e mostra a miniatura.
fn entregar(i: Arc<Imagem>, m: Monitor) {
    let t = match galeria::nova_foto(&i, m.k) { Ok(t) => t, Err(e) => return falhou(m, &e.to_string()) };
    let (copia, mostra) = (sim("AutoCopy"), sim("ShowCard"));
    if sim("Sound") { som::obturador(); }
    if mostra { paineis::cartao(&t, &i, m); }
    linha(move || {
        let jpg = t.caminho.ends_with(".jpg");
        let b = i.comprimida(jpg);
        let gravou = b.as_ref().map_err(|e| e.message()).and_then(|b| std::fs::write(&t.caminho, b).map_err(|e| e.to_string()));
        t.pronto();
        let p = copia.then(|| preparar(Copia::Foto(&i), if jpg { None } else { b.ok() }));
        na_linha(move || {
            let copiou = p.is_none_or(|p| copiar_pronto(apoio(), &p));
            if let Err(e) = gravou { galeria::esquecer(&t.caminho); let _ = std::fs::remove_file(&t.caminho); return falhou(m, &e); }
            if !copiou { ocupada(m); } else if !mostra { avisar(CERTO, if copia { tr("Captura copiada") } else { tr("Captura guardada") }, &t.nome(), Some(m)); }
        });
    });
}
fn gravar(a: RECT, m: Monitor) {
    let gif = txt("Movie") == "Gif";
    let c = match galeria::novo_caminho(if gif { "gif" } else { "mp4" }, true, true) { Ok(c) => c, Err(e) => return falhou(m, &e.to_string()) };
    let g = Arc::new(Gravacao::nova(a, m, c.clone(), gif, num("Fps").clamp(10.0, 60.0) as u32, sim("RecordSound"), sim("RecordMic"), sim("RecordCursor")));
    com(|x| x.gravacao = Some(g.clone()));
    bandeja(NIM_MODIFY);
    let (q, f) = (paineis::contorno(a, m.k, true), paineis::faixa_de_gravar(g.clone()));
    linha(move || {
        let r = g.rodar();
        na_linha(move || {
            q.fechar();
            f.fechar();
            com(|x| x.gravacao = None);
            bandeja(NIM_MODIFY);
            match r {
                Ok(None) => {}
                Err(e) => falhou(m, &e),
                Ok(Some(i)) => { let t = galeria::novo_filme(c); if sim("ShowCard") { paineis::cartao(&t, &i, m); } else { avisar(CERTO, tr("Gravação guardada"), &t.nome(), Some(m)); } }
            }
        });
    });
}

// ---- O que se faz com uma captura ----

pub fn editar(t: Tiro, i: Option<Rc<Imagem>>) {
    if t.filme { return crate::casa::abrir_no_view(&t.caminho); }
    t.esperar();
    match i.or_else(|| Imagem::abrir(&t.caminho).map(Rc::new)) { Some(i) => super::editor::abrir(t, i), None => avisar(ATENCAO, tr("Não deu para abrir a imagem"), &t.nome(), None) }
}
pub fn copiar_tiro(t: Tiro, m: Monitor) {
    linha(move || { t.esperar(); let p = if t.filme { Some(preparar(Copia::Arquivo(&t.caminho), None)) } else { Imagem::abrir(&t.caminho).map(|i| preparar(Copia::Foto(&i), None)) }; na_linha(move || match p { Some(p) => if !copiar_pronto(apoio(), &p) { ocupada(m); }, None => avisar(ATENCAO, tr("Não deu para abrir a imagem"), &t.nome(), Some(m)) }); });
}
pub fn salvar(t: Tiro, m: Monitor) { match galeria::salvar(&t) { Ok(t) => avisar(CERTO, tr("Captura guardada"), &t.nome(), Some(m)), Err(e) => falhou(m, &e.to_string()) } }
pub fn ver_na_pasta(t: Tiro) { linha(move || { t.esperar(); crate::task::acoes::abrir_local(&t.caminho); }); }
pub fn apagar(t: &Tiro) { t.esperar(); galeria::esquecer(&t.caminho); if std::path::Path::new(&t.caminho).exists() { unsafe { crate::andamento::comecar(crate::obra::Obra::Lixeira, vec![t.caminho.clone()], false); } } }
pub fn abrir_pasta() { let p = galeria::pasta(); let _ = std::fs::create_dir_all(&p); crate::casco::abrir(&p); }

// ---- Perto do relogio ----

fn bolinha() -> isize {
    unsafe {
        let n = GetSystemMetrics(SM_CXSMICON).max(16) as u32;
        let Some(i) = Imagem::desenhar(n, n, true, |d| { let f = n as f32; d.bola(f / 2.0, f / 2.0, f / 2.0 - 0.5, tinta(0xFFFF3B30)); d.cheio(area(f * 0.34, f * 0.34, f * 0.32, f * 0.32), f * 0.04, tinta(0xFFFFFFFF)); }) else { return 0 };
        use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
        let (c, m) = (CreateBitmap(n as i32, n as i32, 1, 32, Some(i.p.as_ptr() as *const _)), CreateBitmap(n as i32, n as i32, 1, 1, None));
        let h = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmColor: c, hbmMask: m, ..Default::default() }).map_or(0, |h| h.0 as isize);
        let _ = (DeleteObject(c.into()), DeleteObject(m.into()));
        h
    }
}
fn bandeja(o_que: NOTIFY_ICON_MESSAGE) {
    // No ensaio, um segundo icone so confundiria.
    if TESTE.load(SeqCst) { return; }
    unsafe {
        let (h, grava) = com(|a| (a.anfitria, a.gravacao.is_some()));
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h.h(), uID: 2, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: BANDEJA, ..Default::default() };
        n.hIcon = if grava { let v = com(|a| a.vermelho); let v = if v == 0 { bolinha() } else { v }; com(|a| a.vermelho = v); HICON(v as *mut _) } else { GetModuleHandleW(None).ok().and_then(|e| LoadIconW(Some(e.into()), PCWSTR(5 as *const u16)).ok()).unwrap_or_default() };
        for (d, c) in n.szTip.iter_mut().zip(if grava { tr("Parar gravação") } else { "MacSnap" }.encode_utf16()) { *d = c; }
        let _ = Shell_NotifyIconW(o_que, &n);
    }
}
fn mostrar_inicial() {
    // Clicar no icone com a tela aberta ja a fechou, ao tirar o foco dela: nao abre de novo.
    if com(|a| a.saiu.is_some_and(|s| s.elapsed() < Duration::from_millis(300))) { return; }
    if let Some(j) = com(|a| a.inicial).filter(|j| j.viva()) { return j.mostrar(true); }
    let j = paineis::inicial();
    com(|a| a.inicial = j);
    if j.is_some() { com(|a| a.anfitria).tempo(2, 60); }
}
fn menu_da_bandeja() {
    let v = [(Jeito::Area, AREA, "Capturar uma área"), (Jeito::Janela, FOTO_JANELA, "Capturar uma janela"), (Jeito::Tela, TELA, "Capturar a tela inteira"), (Jeito::Gravar, GRAVAR_TELA, "Gravar a tela"), (Jeito::Rolar, ROLAR, "Capturar com rolagem"), (Jeito::Texto, LER, "Copiar o texto de uma área"), (Jeito::Barra, BARRA, "Todas as opções")];
    let mut m: Vec<_> = v.iter().enumerate().map(|(n, (j, i, t))| crate::menu::Item { ponta: atalhos::texto(*j), ..item(i, tr(*t), false, Fazer::Escolha(n)) }).collect();
    let i = |icone, t: &'static str, n| item(icone, tr(t), false, Fazer::Escolha(n));
    m.extend([risco(), i(PASTA, "Abrir pasta", 20), i(AJUSTE, "Ajustes…", 21), risco(), i(FORCA, "Sair", 22)]);
    match menu(m) { Some(20) => abrir_pasta(), Some(21) => super::opcoes::abrir(0), Some(22) => { crate::casa::ligar("snap", false); sair() } Some(n) => if let Some(j) = v.get(n) { depois(j.0) }, None => {} }
}
struct Anfitria { barra: u32 }
impl Peca for Anfitria {
    fn pintar(&mut self, _: &crate::tela::Tela, _: f32, _: f32) {}
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Cru(WM_HOTKEY, id, _) => if let Some(m) = atalhos::qual(id) { adiar(move || rodar(m)); },
            E::Cru(BANDEJA, _, l) => match l as u32 & 0xFFFF { WM_LBUTTONUP => adiar(|| match com(|a| a.gravacao.clone()) { Some(g) => g.terminar(), None => mostrar_inicial() }), WM_RBUTTONUP => adiar(menu_da_bandeja), _ => {} },
            // O Explorer renasceu: o icone precisa ser posto de novo.
            E::Cru(m, ..) if m == self.barra => adiar(|| bandeja(NIM_ADD)),
            // De quando a tela inicial some.
            E::Tempo(2) => adiar(move || if com(|a| { let foi = a.inicial.is_none_or(|j| !j.viva()); if foi { (a.inicial, a.saiu) = (None, Some(Instant::now())); } foi }) { j.parar(2); }),
            E::Tempo(3) => adiar(sair),
            E::Tempo(n @ 100..=107) => { j.parar(n); let m = [Jeito::Area, Jeito::Janela, Jeito::Tela, Jeito::Barra, Jeito::Gravar, Jeito::Rolar, Jeito::Texto, Jeito::Repetir][n - 100]; adiar(move || rodar(m)); }
            _ => return false,
        }
        true
    }
}
/// Sair no meio de uma gravacao a encerra direito, em vez de perder o video.
pub fn sair() {
    let (j, g) = com(|a| { a.saindo += 1; (a.anfitria, a.gravacao.clone().filter(|_| a.saindo < 100)) });
    if let Some(g) = g { g.terminar(); j.tempo(3, 100); return; }
    j.parar(3);
    for t in galeria::todos() { t.esperar(); }
    unsafe { PostQuitMessage(0); }
}

// ---- Vida ----

pub fn aberto() -> bool { apoio() != 0 }
pub fn fechar() { na_linha(sair); }
fn atender(p: Pedido) { match p { Pedido::Mostrar => mostrar_inicial(), Pedido::Fundo => {} Pedido::Recorte => rodar(Jeito::Barra), Pedido::Gravar => rodar(Jeito::Gravar), Pedido::Ajustes => super::opcoes::abrir(0) } }
/// O app separado encerra pela mesma porta que o instalador dele usa. Depois, quem chamar por ele encontra este aqui.
fn no_lugar_do_antigo() {
    unsafe {
        if let Ok(s) = OpenEventW(EVENT_MODIFY_STATE, false, w!("MacSnap.Sair")) { let _ = SetEvent(s); let _ = CloseHandle(s); }
        for _ in 0..50 { let Ok(h) = OpenEventW(SYNCHRONIZATION_ACCESS_RIGHTS(0x100000), false, w!("MacSnap.Abrir")) else { break }; let _ = CloseHandle(h); std::thread::sleep(Duration::from_millis(100)); }
        let (Ok(a), Ok(r)) = (CreateEventW(None, false, false, w!("MacSnap.Abrir")), CreateEventW(None, false, false, w!("MacSnap.Recortar"))) else { return };
        let (a, r) = (a.0 as isize, r.0 as isize);
        linha(move || loop { let v = [HANDLE(a as *mut _), HANDLE(r as *mut _)]; let p = match WaitForMultipleObjects(&v, false, INFINITE).0 { 0 => Pedido::Mostrar, 1 => Pedido::Recorte, _ => return }; if !na_linha(move || atender(p)) { return; } });
    }
}
/// O laco do modulo. Se ja estiver aberto, so entrega o pedido.
pub fn abrir(p: Pedido) {
    if aberto() { na_linha(move || atender(p)); return; }
    unsafe {
        ajustes::abrir();
        if !TESTE.load(SeqCst) { no_lugar_do_antigo(); }
        let Ok(j) = super::peca::abrir(Molde { modo: Modo::Nada, oculta: false, titulo: "MacSnap Anfitria".into(), ..Default::default() }, Anfitria { barra: RegisterWindowMessageW(w!("TaskbarCreated")) }) else { return };
        por_apoio(j.0);
        com(|a| a.anfitria = j);
        bandeja(NIM_ADD);
        atalhos::registrar();
        atalhos::acertar_recorte();
        adiar(move || atender(p));
        let mut m = MSG::default();
        drenar();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); drenar(); }
        bandeja(NIM_DELETE);
        por_apoio(0);
        ajustes::guardar();
    }
}
