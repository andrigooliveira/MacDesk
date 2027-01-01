//! O menu do botao direito, no desenho dos menus do MacBar: cantos redondos, icones coloridos e o escolhido em azul.
//! Um menu dentro do outro abre ao lado; so o primeiro recebe o mouse e o teclado, e cuida de todos.
use crate::ajustes::tema_claro;
use crate::janela::Fazer;
use crate::tela::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub type Figura = Rc<(u32, u32, Vec<u8>)>;
/// Lidos so quando o menu abre: alguns programas demoram para responder.
pub type Filhos = Rc<dyn Fn() -> Vec<Item>>;
/// Texto vazio vira risco.
#[derive(Clone)]
pub struct Item { pub icone: &'static str, pub figura: Option<Figura>,
    /// As duas cores e o simbolo de um cenario do MacTV.
    pub azulejo: Option<((u32, u32), &'static str)>,
    pub texto: String, pub ponta: String, /** Uma luz antes da ponta: verde, ligado; cinza, desligado. */ pub luz: Option<bool>, pub marcado: bool, pub inativo: bool, pub filhos: Option<Filhos>, pub acao: Fazer }
impl Item { fn serve(&self) -> bool { !self.texto.is_empty() && !self.inativo } }
pub fn item(icone: &'static str, texto: impl Into<String>, marcado: bool, acao: Fazer) -> Item { Item { icone, figura: None, azulejo: None, texto: texto.into(), ponta: String::new(), luz: None, marcado, inativo: false, filhos: None, acao } }
pub fn pai(icone: &'static str, texto: impl Into<String>, filhos: Filhos) -> Item { Item { filhos: Some(filhos), ..item(icone, texto, false, Fazer::Nada) } }
pub fn risco() -> Item { item("", "", false, Fazer::Nada) }
/// Tira os riscos das pontas e os repetidos.
pub fn limpar(v: Vec<Item>) -> Vec<Item> {
    let mut r: Vec<Item> = vec![];
    for i in v { if !i.texto.is_empty() || r.last().is_some_and(|u| !u.texto.is_empty()) { r.push(i); } }
    if r.last().is_some_and(|u| u.texto.is_empty()) { r.pop(); }
    r
}

/// Folga em volta para a sombra.
pub const HALO: f32 = 16.0;
const DENTRO: f32 = 6.0;
const ALTURA: f32 = 30.0;
const RISCO: f32 = 11.0;
fn altura(i: &Item) -> f32 { if i.texto.is_empty() { RISCO } else { ALTURA } }
const RECUO: f32 = 39.0;
const ESPERA: usize = 2;

struct Nivel { h: isize, itens: Vec<Item>, figuras: Vec<Option<ID2D1Bitmap>>, onde: POINT, k: f32, w: f32, a: f32, sobre: Option<usize>, aberto: Option<usize> }
struct Aberto { tela: Tela, niveis: Vec<Nivel>, claro: bool, espera: Option<(usize, usize)>, prazo: Option<Instant>, /** O botao que abriu o menu ja foi solto. */ solto: bool, fim: Option<Fazer> }
// Um por linha de execucao: cada modulo tem a sua.
thread_local! { static MENU: Cell<isize> = const { Cell::new(0) }; static ONDE: Cell<Option<POINT>> = const { Cell::new(None) }; }
fn apertado() -> bool { [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } < 0) }
/// O proximo menu abre neste ponto, e nao onde esta o mouse.
pub fn abrir_em(p: POINT) { ONDE.set(Some(p)); }

fn medir(d: &Tela, itens: &[Item]) -> (f32, f32) {
    let w = itens.iter().map(|i| RECUO + d.medida(&i.texto, 13.0, false) + if i.ponta.is_empty() { 0.0 } else { 28.0 + d.medida(&i.ponta, 12.0, false) } + if i.luz.is_some() { 14.0 } else { 0.0 } + if i.marcado || i.filhos.is_some() { 30.0 } else { 0.0 } + 11.0).fold(200.0f32, f32::max).min(420.0).ceil();
    (w + (DENTRO + HALO) * 2.0, itens.iter().map(altura).sum::<f32>() + (DENTRO + HALO) * 2.0)
}
fn areas(itens: &[Item], w: f32) -> Vec<Area> {
    let mut y = HALO + DENTRO;
    itens.iter().map(|i| { let h = altura(i); let a = area(HALO + DENTRO, y, w - (HALO + DENTRO) * 2.0, h); y += h; a }).collect()
}
fn figuras(d: &Tela, itens: &[Item]) -> Vec<Option<ID2D1Bitmap>> { itens.iter().map(|i| i.figura.as_ref().and_then(|f| d.imagem(f.0, f.1, &f.2))).collect() }
/// O cartao de todas as nossas janelas, com a sombra em volta.
pub fn moldura(d: &Tela, w: f32, h: f32, claro: bool) {
    let c = area(HALO, HALO, w - HALO * 2.0, h - HALO * 2.0);
    // Sombra: camadas finas que somam para dentro.
    for i in 0..12 { let f = 12.0 - i as f32; d.cheio(area(c.x - f, c.y - f + 4.0, c.w + f * 2.0, c.h + f * 2.0), 12.0 + f, tinta(if claro { 0x05000000 } else { 0x0A000000 })); }
    d.cheio(c, 12.0, tinta(if claro { 0xFFEBEBEE } else { 0xFF252527 }));
    d.contorno(c, 12.0, tinta(if claro { 0x30000000 } else { 0x48FFFFFF }), 1.0);
}
fn desenhar(d: &Tela, itens: &[Item], figuras: &[Option<ID2D1Bitmap>], w: f32, h: f32, sobre: Option<usize>, claro: bool) {
    let t = tema(claro);
    moldura(d, w, h, claro);
    for (n, (i, a)) in itens.iter().zip(areas(itens, w)).enumerate() {
        if i.texto.is_empty() { d.linha(a.x + 9.0, a.y + 5.0, a.w - 18.0, t.sobre); continue; }
        let em = sobre == Some(n) && !i.inativo;
        if em { d.cheio(a, 8.0, t.destaque); }
        let (cor, fraca) = if em { (tinta(0xFFFFFFFF), tinta(0xC0FFFFFF)) } else if i.inativo && !(n == 0 && !i.icone.is_empty()) { (t.fraco, t.fraco) } else { (t.texto, t.fraco) };
        let q = area(a.x + 9.0, a.y + 6.0, 18.0, 18.0);
        if let Some((c, s)) = i.azulejo { d.azulejo(q, c, s); } else if !i.icone.is_empty() { d.colorido(i.icone, q); } else if let Some(Some(b)) = figuras.get(n) { d.por(b, q, if i.inativo { 0.5 } else { 1.0 }); }
        let mut dir = a.x + a.w - 11.0;
        if i.marcado { d.simbolo("\u{E73E}", area(dir - 14.0, a.y, 14.0, a.h), 12.0, cor); dir -= 24.0; }
        if i.filhos.is_some() { d.simbolo("\u{E76C}", area(dir - 10.0, a.y, 12.0, a.h), 9.0, fraca); dir -= 22.0; }
        if !i.ponta.is_empty() { let m = d.medida(&i.ponta, 12.0, false).ceil() + 2.0; d.texto(&i.ponta, area(dir - m, a.y, m, a.h), 12.0, false, Lado::Dir, fraca); dir -= m; if let Some(l) = i.luz { d.cheio(area(dir - 12.0, a.y + a.h / 2.0 - 4.0, 8.0, 8.0), 4.0, tinta(if l { 0xFF30D158 } else { 0xFF8E8E93 })); dir -= 14.0; } dir -= 12.0; }
        d.texto(&i.texto, area(a.x + RECUO, a.y, dir - a.x - RECUO, a.h), 13.0, false, Lado::Esq, cor);
    }
}
/// Para as fotos: o menu sem janela.
pub fn foto(arquivo: &str, d: &Tela, itens: &[Item], claro: bool) -> windows::core::Result<()> {
    let (w, h) = medir(d, itens);
    let prontas = figuras(d, itens);
    foto_bmp(arquivo, (w * 1.5) as i32, (h * 1.5) as i32, |dc, a, b| { let _ = d.pintar(dc, a, b, 1.5, tinta(0xFF5B7C99), || desenhar(d, itens, &prontas, w, h, Some(1), claro)); })
}

unsafe fn aberto<'a>() -> Option<&'a mut Aberto> { unsafe { (GetWindowLongPtrW(HWND(MENU.get() as *mut _), GWLP_USERDATA) as *mut Aberto).as_mut() } }
unsafe fn pintar(m: &Aberto, n: usize, onde: Option<POINT>) {
    let Some(v) = m.niveis.get(n) else { return };
    unsafe { entregar_desenho(HWND(v.h as *mut _), &m.tela, (v.w * v.k).ceil() as i32, (v.a * v.k).ceil() as i32, v.k, onde, || desenhar(&m.tela, &v.itens, &v.figuras, v.w, v.a, v.sobre, m.claro)); }
}
impl Nivel {
    fn dentro(&self, p: POINT) -> (f32, f32) { ((p.x - self.onde.x) as f32 / self.k, (p.y - self.onde.y) as f32 / self.k) }
    fn tem(&self, p: POINT) -> bool { let (x, y) = self.dentro(p); area(HALO, HALO, self.w - HALO * 2.0, self.a - HALO * 2.0).tem(x, y) }
    fn em(&self, p: POINT) -> Option<usize> { let (x, y) = self.dentro(p); areas(&self.itens, self.w).iter().position(|a| a.tem(x, y)).filter(|i| self.itens[*i].serve()) }
}
/// O menu sob este ponto da tela, do mais novo para o primeiro.
fn achar(m: &Aberto, p: POINT) -> Option<usize> { m.niveis.iter().rposition(|n| n.tem(p)) }

/// Onde um menu cabe. `lado`: o cartao e a linha de quem o abriu, ou None para abrir no mouse.
unsafe fn criar(tela: &Tela, itens: Vec<Item>, lado: Option<(RECT, i32)>, no_meio: bool) -> Option<Nivel> {
    unsafe {
        let eu = GetModuleHandleW(None).ok()?;
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        if lado.is_none() { p = ONDE.take().unwrap_or(p); }
        if no_meio { p = POINT::default(); }
        if let Some((r, y)) = lado { p = POINT { x: r.right, y }; }
        let monitor = MonitorFromPoint(lado.map_or(p, |(r, y)| POINT { x: (r.left + r.right) / 2, y }), MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (w, a) = medir(tela, &itens);
        let t = i.rcWork;
        let k = (dx as f32 / 96.0).min((t.bottom - t.top) as f32 / a);
        let (l, h, halo, folga) = ((w * k).ceil() as i32, (a * k).ceil() as i32, (HALO * k) as i32, (DENTRO * k) as i32);
        let onde = match lado {
            // Ao lado, com a primeira linha na altura de quem abriu; sem espaco, do outro lado.
            Some((r, y)) => {
                let dir = r.right - halo - 3;
                let x = if dir + l - halo <= t.right { dir } else { r.left - l + halo + 3 };
                POINT { x: x.max(t.left - halo), y: (y - halo - folga).min(t.bottom - h + halo).max(t.top - halo) }
            }
            None if no_meio => POINT { x: (t.left + t.right - l) / 2, y: (t.top + t.bottom - h) / 2 },
            // Sem espaco embaixo, abre para cima, como os do Windows.
            None => POINT { x: (p.x - halo).min(t.right - l + halo).max(t.left - halo), y: (if p.y + h - halo * 2 > t.bottom { p.y - h + halo } else { p.y - halo }).max(t.top - halo) },
        };
        let estilo = WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST | if lado.is_some() { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) };
        let j = CreateWindowExW(estilo, w!("MacDesk.Menu"), w!("MacDesk"), WS_POPUP, onde.x, onde.y, l, h, None, None, Some(eu.into()), None).ok()?;
        Some(Nivel { h: j.0 as isize, figuras: figuras(tela, &itens), itens, onde, k, w, a, sobre: None, aberto: None })
    }
}
/// Fecha os que abriram depois do nivel `n`.
unsafe fn podar(m: &mut Aberto, n: usize) {
    while m.niveis.len() > n + 1 { if let Some(v) = m.niveis.pop() { unsafe { let _ = DestroyWindow(HWND(v.h as *mut _)); } } }
    if let Some(v) = m.niveis.get_mut(n) { v.aberto = None; }
}
/// Abre o menu de dentro deste item. Ler os itens pode rodar codigo de outros programas: o estado fica livre enquanto isso.
unsafe fn entrar(n: usize, i: usize, teclado: bool) {
    unsafe {
        let Some(m) = aberto() else { return };
        m.espera = None;
        if m.niveis.get(n).is_none_or(|v| v.aberto == Some(i) && !teclado) { return; }
        podar(m, n);
        let Some(f) = m.niveis[n].itens.get(i).and_then(|i| i.filhos.clone()) else { return };
        let v = limpar(f());
        let Some(m) = aberto().filter(|m| m.fim.is_none() && m.niveis.len() == n + 1 && !v.is_empty()) else { return };
        let q = &m.niveis[n];
        let (l, a) = (areas(&q.itens, q.w)[i], |v: f32| (v * q.k) as i32);
        let cartao = RECT { left: q.onde.x + a(HALO), top: 0, right: q.onde.x + a(q.w - HALO), bottom: 0 };
        // A mesma borda serve para os dois lados: o de dentro encosta no de fora.
        let Some(mut novo) = criar(&m.tela, v, Some((cartao, q.onde.y + a(l.y))), false) else { return };
        if teclado { novo.sobre = novo.itens.iter().position(|i| i.serve()); }
        let (h, onde) = (HWND(novo.h as *mut _), novo.onde);
        m.niveis.push(novo);
        (m.niveis[n].aberto, m.niveis[n].sobre) = (Some(i), Some(i));
        pintar(m, n, None);
        pintar(m, n + 1, Some(onde));
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
}

/// Abre onde esta o mouse e espera a escolha. Roda as mensagens das janelas por dentro: ninguem pode estar usando o estado.
pub unsafe fn escolher(itens: Vec<Item>) -> Fazer { unsafe { rodar(itens, None) } }
/// Uma pergunta no meio da tela principal. Sem resposta a tempo, vale a segunda opcao: a pessoa pode nem estar vendo a tela.
pub unsafe fn confirmar(icone: &'static str, titulo: &str, sim: &str, nao: &str, segundos: u64) -> bool {
    let v = vec![Item { inativo: true, ..item(icone, titulo, false, Fazer::Nada) }, risco(), item("", sim, false, Fazer::Sim), item("", nao, false, Fazer::Nada)];
    matches!(unsafe { rodar(v, Some(Duration::from_secs(segundos))) }, Fazer::Sim)
}
unsafe fn rodar(itens: Vec<Item>, prazo: Option<Duration>) -> Fazer {
    unsafe {
        // Um por vez: o segundo pedido fecha o primeiro.
        if let Some(m) = aberto() { m.fim = Some(Fazer::Nada); return Fazer::Nada; }
        let Ok(eu) = GetModuleHandleW(None) else { return Fazer::Nada };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: w!("MacDesk.Menu"), ..Default::default() });
        let Ok(tela) = Tela::nova(true) else { return Fazer::Nada };
        let Some(n) = criar(&tela, limpar(itens), None, prazo.is_some()) else { return Fazer::Nada };
        let (j, onde) = (HWND(n.h as *mut _), n.onde);
        let mut m = Box::new(Aberto { tela, niveis: vec![n], claro: tema_claro(), espera: None, prazo: prazo.map(|p| Instant::now() + p), solto: !apertado(), fim: None });
        if prazo.is_some() { m.niveis[0].sobre = Some(2); }
        SetWindowLongPtrW(j, GWLP_USERDATA, &mut *m as *mut Aberto as isize);
        MENU.set(j.0 as isize);
        pintar(&m, 0, Some(onde));
        let _ = ShowWindow(j, SW_SHOW);
        let _ = SetForegroundWindow(j);
        // Os cliques nas nossas outras janelas chegam aqui e so fecham o menu; os de fora, o relogio ve.
        if prazo.is_none() { SetCapture(j); }
        SetTimer(Some(j), 1, 40, None);
        let mut g = MSG::default();
        let mut sair = None;
        while aberto().is_some_and(|m| m.fim.is_none()) {
            if !GetMessageW(&mut g, None, 0, 0).as_bool() { sair = Some(g.wParam.0 as i32); break; }
            let _ = TranslateMessage(&g);
            DispatchMessageW(&g);
        }
        let r = aberto().and_then(|m| { podar(m, 0); m.fim.take() }).unwrap_or(Fazer::Nada);
        MENU.set(0);
        SetWindowLongPtrW(j, GWLP_USERDATA, 0);
        let _ = ReleaseCapture();
        let _ = DestroyWindow(j);
        if let Some(c) = sair { PostQuitMessage(c); }
        r
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(e) = aberto().filter(|_| MENU.get() == h.0 as isize) else { return DefWindowProcW(h, m, w, l) };
        let ponto = |e: &Aberto| POINT { x: e.niveis[0].onde.x + (l.0 as i16) as i32, y: e.niveis[0].onde.y + ((l.0 >> 16) as i16) as i32 };
        match m {
            WM_MOUSEMOVE => {
                let p = ponto(e);
                let n = achar(e, p);
                for i in 0..e.niveis.len() {
                    // Quem abriu um menu segue aceso enquanto o mouse esta dentro dele.
                    let s = if n == Some(i) { e.niveis[i].em(p) } else { e.niveis[i].aberto };
                    if s == e.niveis[i].sobre { continue; }
                    e.niveis[i].sobre = s;
                    pintar(e, i, None);
                }
                // So depois de parar um instante: na diagonal para o menu de dentro, o mouse cruza outras linhas.
                let quer = n.and_then(|n| e.niveis[n].sobre.filter(|i| e.niveis[n].aberto != Some(*i)).map(|i| (n, i)));
                if quer != e.espera { e.espera = quer; if quer.is_some() { SetTimer(Some(h), ESPERA, 170, None); } else { let _ = KillTimer(Some(h), ESPERA); } }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => if achar(e, ponto(e)).is_none() && e.prazo.is_none() { e.fim = Some(Fazer::Nada); },
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let p = ponto(e);
                if let Some((n, i)) = achar(e, p).and_then(|n| Some((n, e.niveis[n].em(p)?))) { if e.niveis[n].itens[i].filhos.is_some() { entrar(n, i, false); } else { e.fim = Some(e.niveis[n].itens[i].acao.clone()); } }
            }
            WM_ACTIVATE if w.0 & 0xFFFF == 0 => if e.prazo.is_none() { e.fim = Some(Fazer::Nada) },
            WM_TIMER if w.0 == ESPERA => {
                let _ = KillTimer(Some(h), ESPERA);
                if let Some((n, i)) = e.espera.take() { if n < e.niveis.len() { if e.niveis[n].itens[i].filhos.is_some() { entrar(n, i, false); } else { podar(e, n); } } }
            }
            WM_TIMER if e.prazo.is_some() => {
                let falta = e.prazo.map_or(0, |p| p.saturating_duration_since(Instant::now()).as_millis().div_ceil(1000));
                if falta == 0 { e.fim = Some(Fazer::Nada); return LRESULT(0); }
                let (n, texto) = (e.niveis[0].itens.len() - 1, format!("{falta} s"));
                if e.niveis[0].itens[n].ponta != texto { e.niveis[0].itens[n].ponta = texto; pintar(e, 0, None); }
            }
            WM_TIMER => {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                // O menu da barra abre ao apertar: o mesmo clique, ainda apertado, nao pode fecha-lo.
                if !apertado() { e.solto = true; } else if e.solto && achar(e, p).is_none() { e.fim = Some(Fazer::Nada); }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let u = e.niveis.len() - 1;
                let sobre = e.niveis[u].sobre;
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE | VK_LEFT if u > 0 => podar(e, u - 1),
                    VK_ESCAPE | VK_MENU | VK_F10 => e.fim = Some(Fazer::Nada),
                    t @ (VK_RETURN | VK_SPACE | VK_RIGHT) => if let Some(i) = sobre { if e.niveis[u].itens[i].filhos.is_some() { entrar(u, i, true); } else if t != VK_RIGHT { e.fim = Some(e.niveis[u].itens[i].acao.clone()); } },
                    t @ (VK_DOWN | VK_UP) => {
                        let n = e.niveis[u].itens.len();
                        let passo = if t == VK_DOWN { 1 } else { n - 1 };
                        let mut i = sobre.unwrap_or(if t == VK_DOWN { n - 1 } else { 0 });
                        for _ in 0..n { i = (i + passo) % n; if e.niveis[u].itens[i].serve() { break; } }
                        e.niveis[u].sobre = Some(i);
                        pintar(e, u, None);
                    }
                    _ => {}
                }
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

pub unsafe fn entregar_desenho(h: HWND, tela: &Tela, w: i32, a: i32, k: f32, onde: Option<POINT>, f: impl FnOnce()) {
    unsafe {
        let t = SIZE { cx: w, cy: a };
        let dc = CreateCompatibleDC(None);
        if let Some((bmp, _)) = quadro(dc, w, a) {
            let antes = SelectObject(dc, bmp.into());
            let _ = tela.pintar(dc, w, a, k, tinta(0), f);
            let _ = GdiFlush();
            let mistura = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(h, None, onde.as_ref().map(|p| p as *const _), Some(&t), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&mistura), ULW_ALPHA);
            SelectObject(dc, antes);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn cada_linha_no_seu_lugar() {
        let d = Tela::nova(true).unwrap();
        let v = vec![item("", "Abrir", true, Fazer::Nada), risco(), item("", "Um nome comprido que passa muito do que cabe no menu, e segue por mais um tanto", false, Fazer::Nada)];
        let (w, h) = medir(&d, &v);
        let a = areas(&v, w);
        assert!(w <= 420.0 + (HALO + DENTRO) * 2.0);
        assert_eq!(a[2].y + a[2].h + DENTRO + HALO, h);
        assert_eq!(a[1].y, a[0].y + ALTURA);
        // Riscos nas pontas e em dobro somem.
        assert_eq!(limpar(vec![risco(), v[0].clone(), risco(), risco(), v[2].clone(), risco()]).len(), 3);
    }
}
