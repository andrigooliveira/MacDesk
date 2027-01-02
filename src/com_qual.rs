//! Com qual programa abrir um arquivo, no lugar da pergunta do Windows: sem o Explorer, a dele aparece vazia.
use crate::idioma::{tr, trf};
use crate::aviso;
use crate::bar::icones::{self, Icone};
use crate::bar::{self, CASA, ajustes, programas};
use crate::casco;
use crate::files::escolher::Escolha;
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca};
use crate::snap::tomada::{self, Monitor, alt, larg};
use crate::tela::*;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR};

const LARGO: f32 = 400.0; const MARGEM: f32 = 20.0; const DENTRO: f32 = LARGO - MARGEM * 2.0; const LINHA: f32 = 44.0; const CABEM: usize = 7; const DO_TITULO: f32 = 21.0; const BOTAO: f32 = 32.0; const SEMPRE: f32 = 42.0; const PISTA: f32 = 14.0;
const ICONES: usize = 1; const OUTRO: usize = 2;
/// `quem`: o caminho do .exe ou o identificador de um aplicativo da loja. Sem `handler`, foi a pessoa quem o achou.
struct Um { nome: String, quem: String, handler: Option<IAssocHandler>, icone: Option<Arc<Icone>> }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Linha(usize), Outro, Cancelar, Abrir, Sempre }

static ABERTA: AtomicIsize = AtomicIsize::new(0);
/// O que chega das outras linhas.
static CHEGARAM: Mutex<Vec<(String, Arc<Icone>)>> = Mutex::new(vec![]);
static ACHADO: Mutex<Option<String>> = Mutex::new(None);

// ---- Quem abre ----

fn extensao(c: &str) -> String { Path::new(c).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default() }
/// Nada no computador abre este tipo. Atalhos, programas e os tipos do proprio Windows abrem por outro caminho.
pub fn sem_programa(c: &str) -> bool {
    const DO_WINDOWS: [&str; 14] = [".lnk", ".url", ".exe", ".com", ".bat", ".cmd", ".msi", ".scr", ".cpl", ".appref-ms", ".library-ms", ".search-ms", ".searchconnector-ms", ".website"];
    let e = extensao(c);
    Path::new(c).is_file() && !DO_WINDOWS.contains(&e.as_str()) && ninguem(&e)
}
fn ninguem(e: &str) -> bool {
    e.len() < 2 || ![ASSOCSTR_COMMAND, ASSOCSTR_DELEGATEEXECUTE, ASSOCSTR_DROPTARGET, ASSOCSTR_APPID].into_iter().any(|q| unsafe {
        let mut n = 0;
        // So o tamanho: nada de texto quando nao ha.
        let _ = AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, q, &HSTRING::from(e), None, None, &mut n);
        n > 1
    })
}
fn tomar(p: windows::core::Result<PWSTR>) -> String { p.map_or(String::new(), |p| unsafe { let t = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); t }) }
/// Os recomendados primeiro, na ordem do Windows; depois os outros, por nome.
fn candidatos(e: &str) -> Vec<Um> {
    let mut v: Vec<(bool, Um)> = vec![];
    unsafe {
        let Ok(l) = SHAssocEnumHandlers(&HSTRING::from(if e.len() < 2 { ".macdesk-sem-tipo" } else { e }), ASSOC_FILTER_NONE) else { return vec![] };
        loop {
            let (mut u, mut n) = ([None], 0);
            if l.Next(&mut u, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(h) = u[0].take() else { break };
            let (nome, quem) = (tomar(h.GetUIName()), tomar(h.GetName()));
            if nome.trim().is_empty() || v.iter().any(|(_, x)| x.quem.eq_ignore_ascii_case(&quem) || x.nome.eq_ignore_ascii_case(&nome)) { continue; }
            v.push((h.IsRecommended() == S_OK, Um { nome, quem, handler: Some(h), icone: None }));
        }
    }
    let (sim, mut nao): (Vec<_>, Vec<_>) = v.into_iter().partition(|x| x.0);
    nao.sort_by_key(|x| x.1.nome.to_lowercase());
    sim.into_iter().chain(nao).map(|x| x.1).collect()
}
fn abrir_nele(u: &Um, arquivo: &str) -> windows::core::Result<()> {
    crate::files::alheias::esperar_nova();
    match &u.handler {
        Some(h) => { let alvo = if u.quem.contains(":\\") { u.quem.clone() } else { format!("shell:appsfolder\\{}", u.quem) }; crate::sozinho::com_socorro(&alvo, || unsafe { h.Invoke(&casco::dados(&[arquivo.to_string()])?) }) }
        None => std::process::Command::new(&u.quem).arg(arquivo).current_dir(Path::new(arquivo).parent().unwrap_or(Path::new("C:\\"))).spawn().map(|_| ()).map_err(|e| windows::core::Error::from_hresult(WIN32_ERROR(e.raw_os_error().unwrap_or(1) as u32).to_hresult())),
    }
}
/// So para um tipo que ninguem abre: trocar uma escolha que ja existe, o Windows so deixa nas Configuracoes dele.
fn guardar_sempre(u: &Um, e: &str) -> bool {
    if crate::ajustes::TESTE.load(SeqCst) || !ninguem(e) || e.len() < 2 { return false; }
    if u.quem.contains(":\\") {
        let id = format!("MacDesk.Com{e}");
        let por = |c: &str, v: &str| { let d = crate::ajustes::largo(v); unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"Software\Classes\{c}")), None, REG_SZ.0, Some(d.as_ptr() as *const _), d.len() as u32 * 2).is_ok() } };
        if !(por(&format!(r"{id}\shell\open\command"), &format!("\"{}\" \"%1\"", u.quem)) && por(&format!(r"{id}\DefaultIcon"), &format!("\"{}\",0", u.quem)) && por(&id, &format!("Arquivo {}", e[1..].to_uppercase())) && por(e, &id)) { return false; }
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); }
    } else if let Some(h) = &u.handler { unsafe { let _ = h.MakeDefault(&HSTRING::from(format!("Arquivo {}", e[1..].to_uppercase()))); } }
    !ninguem(e)
}

// ---- A janela ----

/// De qualquer linha. Uma por vez: a nova toma o lugar da que estava aberta.
pub fn perguntar(caminho: &str) {
    let c = caminho.to_string();
    let velha = Jan(ABERTA.load(SeqCst));
    if velha.viva() { unsafe { let _ = PostMessageW(Some(velha.h()), WM_CLOSE, Default::default(), Default::default()); } }
    casco::em_outra_linha(move || {
        if !Path::new(&c).exists() { return aviso::mostrar(&casco::nao_abriu(&crate::obra::nome(&c)), tr("O arquivo foi movido, renomeado ou apagado."), vec![]); }
        rodar(c);
    });
}
fn rodar(c: String) {
    let e = extensao(&c);
    let (v, m) = (candidatos(&e), tomada::principal());
    let pede: Vec<(String, String)> = v.iter().map(|u| (u.quem.clone(), u.nome.clone())).collect();
    let Ok(p) = Pergunta::nova(c, v, ninguem(&e) && e.len() > 1) else { return };
    let (onde, k) = lugar(&m, p.alto());
    let px = (28.0 * k * 1.15).ceil() as u32;
    let Ok(j) = peca::abrir(Molde { titulo: tr("Abrir com").into(), onde, k, foco: true, oculta: false, casa: CASA, ..Default::default() }, p) else { return };
    ABERTA.store(j.0, SeqCst);
    CHEGARAM.lock().unwrap().clear();
    casco::em_outra_linha(move || for (q, n) in pede { if !j.viva() { return; } if let Some(i) = icones::ler(&q, &n, px.max(48)) { CHEGARAM.lock().unwrap().push((q, i)); unsafe { let _ = PostMessageW(Some(j.h()), WM_TIMER, WPARAM(ICONES), LPARAM(0)); } } });
    j.pintar_ja();
    j.mostrar(true);
    unsafe { let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); } }
    let _ = ABERTA.compare_exchange(j.0, 0, SeqCst, SeqCst);
}
fn lugar(m: &Monitor, alto: f32) -> (RECT, f32) {
    let (w, h) = (LARGO + HALO * 2.0, alto + HALO * 2.0);
    let k = m.k.min(larg(m.livre) as f32 / w).min(alt(m.livre) as f32 / h);
    let (l, a) = ((w * k).ceil() as i32, (h * k).ceil() as i32);
    let (x, y) = tomada::no_meio(m.livre, l, a, 0);
    (RECT { left: x, top: y, right: x + l, bottom: y + a }, k)
}
/// Quem fica no alto da lista para `q` aparecer.
fn a_vista(q: usize, primeiro: usize) -> usize { if q < primeiro { q } else if q >= primeiro + CABEM { q + 1 - CABEM } else { primeiro } }

struct Pergunta { arquivo: String, titulo: Vec<String>, v: Vec<Um>, qual: usize, primeiro: usize, /** Se o tipo ainda nao tem programa, e a pessoa quer este para sempre. */ sempre: Option<bool>, resto: f32, puxa: Option<f32>, lista: Area, b: Botoes<A>, solto: bool }
impl Pergunta {
    fn nova(arquivo: String, v: Vec<Um>, novo: bool) -> windows::core::Result<Pergunta> {
        let d = Tela::nova(false)?;
        let titulo = d.quebrar_de(&trf("Abrir “{0}” com", &[&aviso::encurtar(&crate::obra::nome(&arquivo))]), DENTRO, 15.0, 4, true);
        Ok(Pergunta { arquivo, titulo, v, qual: 0, primeiro: 0, sempre: novo.then_some(false), resto: 0.0, puxa: None, lista: Area::default(), b: Default::default(), solto: aviso::soltas() })
    }
    fn filas(&self) -> usize { self.v.len().clamp(2, CABEM) }
    fn alto(&self) -> f32 { MARGEM + self.titulo.len() as f32 * DO_TITULO + 14.0 + self.filas() as f32 * LINHA + 8.0 + if self.sempre.is_some() { SEMPRE } else { 0.0 } + 16.0 + BOTAO + MARGEM }
    fn sobra(&self) -> usize { self.v.len().saturating_sub(CABEM) }
    fn pista(&self) -> Option<(Area, Area)> {
        let s = self.sobra();
        if s == 0 { return None; }
        let p = area(self.lista.x + self.lista.w - PISTA, self.lista.y + 6.0, PISTA, self.lista.h - 12.0);
        let h = (p.h * CABEM as f32 / self.v.len() as f32).max(30.0);
        Some((p, area(p.x + 4.0, p.y + (p.h - h) * self.primeiro as f32 / s as f32, 6.0, h)))
    }
    fn puxar(&mut self, y: f32) { if let (Some(de), Some((p, b))) = (self.puxa, self.pista()) { self.primeiro = ((y - de - p.y) / (p.h - b.h) * self.sobra() as f32).round().clamp(0.0, self.sobra() as f32) as usize; } }
    fn andar(&mut self, d: isize) { if !self.v.is_empty() { self.qual = (self.qual as isize + d).clamp(0, self.v.len() as isize - 1) as usize; self.primeiro = a_vista(self.qual, self.primeiro); } }
    fn usar(&mut self, j: Jan, a: A) {
        match a {
            A::Linha(i) => self.qual = i,
            A::Sempre => if let Some(s) = &mut self.sempre { *s = !*s; },
            A::Cancelar => j.fechar(),
            A::Outro => {
                let (r, k, n) = (j.lugar(), j.k(), j.0);
                crate::files::perguntar(n, r, k, || Escolha::de_arquivo(tr("Escolher programa"), tr("Escolher"), tr("Programas"), &["*.exe"]), move |v| if let Some(c) = v.into_iter().next() { *ACHADO.lock().unwrap() = Some(c); unsafe { let _ = PostMessageW(Some(Jan(n).h()), WM_TIMER, WPARAM(OUTRO), LPARAM(0)); } });
            }
            A::Abrir => if self.qual < self.v.len() {
                let u = self.v.swap_remove(self.qual);
                let nome = casco::nao_abriu(&crate::obra::nome(&self.arquivo));
                match abrir_nele(&u, &self.arquivo) {
                    Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => {}
                    Err(e) => aviso::mostrar(&nome, &trf("{0} não abriu. {1}", &[&u.nome, e.message().trim()]), vec![]),
                    Ok(()) => if self.sempre == Some(true) && !guardar_sempre(&u, &extensao(&self.arquivo)) { aviso::mostrar(tr("A escolha não foi guardada"), tr("O Windows não aceitou este programa como padrão para o tipo."), vec![]); },
                }
                j.fechar();
            },
        }
    }
}
impl Peca for Pergunta {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, self.alto());
        bar::fundo(d, c, 20.0);
        let (x, mut y) = (c.x + MARGEM, c.y + MARGEM);
        for l in &self.titulo { d.texto(l, area(x, y, DENTRO, DO_TITULO), 15.0, true, Lado::Meio, t.texto); y += DO_TITULO; }
        y += 14.0;
        self.b.v.clear();
        self.lista = area(x, y, DENTRO, self.filas() as f32 * LINHA + 8.0);
        d.cheio(self.lista, 12.0, t.cartao);
        if self.v.is_empty() { d.texto(tr("Nenhum programa sugerido"), self.lista, 13.0, false, Lado::Meio, t.fraco); }
        let dir = if self.sobra() > 0 { PISTA } else { 4.0 };
        for (n, u) in self.v.iter().enumerate().skip(self.primeiro).take(CABEM) {
            let a = area(x + 4.0, y + 4.0 + (n - self.primeiro) as f32 * LINHA, DENTRO - 4.0 - dir, LINHA);
            let e = n == self.qual;
            if e { d.cheio(a, 9.0, t.destaque); } else if self.b.sobre == Some(A::Linha(n)) { d.cheio(a, 9.0, t.sobre); }
            if let Some(i) = &u.icone { icones::por(d, i, area(a.x + 10.0, a.y + 8.0, 28.0, 28.0), 1.0); }
            d.texto(&u.nome, area(a.x + 50.0, a.y, a.w - 60.0, LINHA), 13.5, false, Lado::Esq, if e { tinta(0xFFFFFFFF) } else { t.texto });
            self.b.v.push((a, A::Linha(n), ""));
        }
        if let Some((_, b)) = self.pista() { d.cheio(b, 3.0, if self.puxa.is_some() { t.fraco } else { t.trilho }); }
        y += self.lista.h;
        if let Some(s) = self.sempre {
            let f = area(x, y + 12.0, DENTRO, 30.0);
            d.texto(&trf("Sempre abrir arquivos {0} assim", &[&extensao(&self.arquivo)]), area(x + 4.0, f.y, DENTRO - 56.0, 30.0), 13.0, false, Lado::Esq, t.texto);
            peca::chave(d, &t, area(x + DENTRO - 42.0, f.y + 4.0, 38.0, 22.0), s);
            self.b.v.push((f, A::Sempre, ""));
            y += SEMPRE;
        }
        y += 16.0;
        let w = [tr("Cancelar"), tr("Abrir")].iter().map(|n| d.medida(n, 13.0, false).ceil() + 24.0).fold(88.0f32, f32::max).min(110.0);
        let lo = (d.medida(tr("Outro programa…"), 13.0, false).ceil() + 28.0).max(140.0).min(DENTRO - w * 2.0 - 16.0);
        for (a, n, q, cheia) in [(area(x, y, lo, BOTAO), tr("Outro programa…"), A::Outro, false), (area(x + DENTRO - w * 2.0 - 8.0, y, w, BOTAO), tr("Cancelar"), A::Cancelar, false), (area(x + DENTRO - w, y, w, BOTAO), tr("Abrir"), A::Abrir, true)] {
            let vale = q != A::Abrir || !self.v.is_empty();
            peca::pilula(d, &t, a, n, (cheia && vale).then_some(t.destaque), self.b.sobre == Some(q), vale);
            if vale { self.b.v.push((a, q, "")); }
        }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(_, y) if self.puxa.is_some() => self.puxar(y),
            E::Move(x, y) => if !self.b.mover(x, y) { return true; },
            E::Saiu => if !self.b.sair() { return true; },
            E::Desce(x, y, duplo) => match self.pista().filter(|p| p.0.tem(x, y)) {
                Some((_, b)) => { self.puxa = Some(if b.folga(4.0).tem(x, y) { y - b.y } else { b.h / 2.0 }); self.puxar(y); }
                None => match self.b.descer(x, y) { Some(A::Linha(i)) if duplo && i == self.qual => { self.b.preso = None; self.usar(j, A::Abrir); return true; } Some(l @ A::Linha(_)) => self.usar(j, l), _ => return true },
            },
            E::Sobe(x, y) => if self.puxa.take().is_none() { if let Some(a) = self.b.subir(x, y).filter(|a| !matches!(a, A::Linha(_))) { self.usar(j, a); } },
            E::Roda(n, x, y) => { self.resto -= n; let p = self.resto.trunc(); self.resto -= p; self.primeiro = (self.primeiro as isize + p as isize).clamp(0, self.sobra() as isize) as usize; self.b.mover(x, y); }
            E::Tecla(VK_UP) => self.andar(-1),
            E::Tecla(VK_DOWN) => self.andar(1),
            E::Tecla(VK_RETURN) => { if self.solto { self.usar(j, A::Abrir); } return true; }
            E::Solta(VK_RETURN) => { self.solto = true; return true; }
            E::Tecla(VK_ESCAPE) | E::Fechar => { j.fechar(); return true; }
            E::Tempo(ICONES) => { j.parar(ICONES); for (q, i) in std::mem::take(&mut *CHEGARAM.lock().unwrap()) { for u in self.v.iter_mut().filter(|u| u.quem == q) { u.icone = Some(i.clone()); } } }
            E::Tempo(OUTRO) => {
                let Some(c) = ACHADO.lock().unwrap().take() else { return true };
                match self.v.iter().position(|u| u.quem.eq_ignore_ascii_case(&c)) {
                    Some(i) => self.qual = i,
                    None => { let nome = programas::nome(&c); self.v.insert(0, Um { icone: icones::ler(&c, &nome, 64), nome, quem: c, handler: None }); self.qual = 0; }
                }
                self.primeiro = a_vista(self.qual, self.primeiro.min(self.sobra()));
                let (r, k) = lugar(&tomada::principal(), self.alto());
                j.escala(k); j.por(r);
            }
            E::Cru(WM_DISPLAYCHANGE, ..) => { let (r, k) = lugar(&tomada::principal(), self.alto()); j.escala(k); j.por(r); }
            E::Cru(WM_DESTROY, ..) => { unsafe { PostQuitMessage(0); } return true; }
            E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
}

pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    let tom = if claro { "claro" } else { "escuro" };
    for (caso, arquivo, n) in [("muitos", r"C:\x\20270101_174130.arquivo", 99), ("dois", r"C:\x\Fotos da viagem de família para a praia no verão com todos os primos (cópia 3).txt", 2), ("nenhum", r"C:\x\sem-tipo", 0)] {
        let mut v = candidatos(&extensao(arquivo));
        v.truncate(n);
        for u in &mut v { u.icone = icones::ler(&u.quem, &u.nome, 64); }
        let mut p = Pergunta::nova(arquivo.into(), v, caso == "muitos")?;
        let alto = p.alto() + HALO * 2.0;
        peca::foto(&format!("{destino}\\com-{caso}-{tom}-{k}.bmp"), &mut p, LARGO + HALO * 2.0, alto, k, if claro { 0xFF9AA5B1 } else { 0xFF10202E })?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn a_escolhida_fica_a_vista() { assert_eq!([a_vista(0, 3), a_vista(4, 3), a_vista(9, 3), a_vista(10, 3)], [0, 3, 3, 4]); }
    #[test] fn sabe_quem_nao_tem_programa() {
        assert!(ninguem(".zzqq-macdesk") && ninguem("") && !ninguem(".txt"));
        assert_eq!((extensao(r"C:\a.b\x.ARQ"), extensao(r"C:\a.b\x")), (".arq".into(), String::new()));
        let p = std::env::temp_dir().join("macdesk-teste.lnk"); std::fs::write(&p, "").unwrap();
        assert!(!sem_programa(&p.display().to_string())); let _ = std::fs::remove_file(p);
    }
}
