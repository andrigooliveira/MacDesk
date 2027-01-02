//! O nosso Executar (Win+R): um campo, o que ja foi usado, programas e pastas conforme se digita. Os erros aparecem nele mesmo.
use crate::idioma::{tr, trf};
use crate::ajustes::{TESTE, de_largo, largo, numero, tema_claro};
use crate::casco;
use crate::janela::PROGRAMAS;
use crate::tela::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::{EM_SETSEL, MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

const MRU: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU";
const CABEM: usize = 7;
const CONHECIDOS: [(&str, &str); 34] = [("calc", "Calculadora"), ("notepad", "Bloco de Notas"), ("mspaint", "Paint"), ("cmd", "Prompt de Comando"), ("powershell", "PowerShell"), ("wt", "Terminal"), ("explorer", "Explorador de Arquivos"), ("taskmgr", "Gerenciador de Tarefas do Windows"), ("control", "Painel de Controle"), ("regedit", "Editor do Registro"), ("services.msc", "Serviços"), ("devmgmt.msc", "Gerenciador de Dispositivos"), ("diskmgmt.msc", "Gerenciamento de Disco"), ("compmgmt.msc", "Gerenciamento do Computador"), ("eventvwr", "Visualizador de Eventos"), ("msconfig", "Configuração do Sistema"), ("msinfo32", "Informações do Sistema"), ("dxdiag", "Diagnóstico do DirectX"), ("winver", "Versão do Windows"), ("cleanmgr", "Limpeza de Disco"), ("resmon", "Monitor de Recursos"), ("perfmon", "Monitor de Desempenho"), ("mstsc", "Área de Trabalho Remota"), ("osk", "Teclado Virtual"), ("magnify", "Lupa"), ("charmap", "Mapa de Caracteres"), ("snippingtool", "Ferramenta de Captura"), ("ncpa.cpl", "Conexões de Rede"), ("appwiz.cpl", "Programas e Recursos"), ("mmsys.cpl", "Som"), ("sysdm.cpl", "Propriedades do Sistema"), ("powercfg.cpl", "Opções de Energia"), ("main.cpl", "Mouse"), ("ms-settings:", "Configurações do Windows")];

// ---- Entender e sugerir ----

fn abrir_nomes(t: &str) -> String {
    let l = HSTRING::from(t);
    unsafe { let n = ExpandEnvironmentStringsW(&l, None); let mut b = vec![0u16; n as usize + 1]; if ExpandEnvironmentStringsW(&l, Some(&mut b)) == 0 { t.into() } else { de_largo(&b) } }
}
/// O programa e o que vai para ele. Sem aspas, vale o caminho mais comprido que existir: "C:\Arquivos de X\a.exe" nunca vira "C:\Arquivos".
fn separar(t: &str) -> (String, String) {
    let t = abrir_nomes(t.trim());
    if let Some(r) = t.strip_prefix('"') { let (a, b) = r.split_once('"').unwrap_or((r, "")); return (a.into(), b.trim().into()); }
    if Path::new(&t).exists() { return (t, String::new()); }
    // Enderecos vao inteiros: https:, shell:, ms-settings:.
    if t.find(':').is_some_and(|i| i > 1 && t[..i].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) { return (t, String::new()); }
    let espacos: Vec<usize> = t.match_indices(' ').map(|i| i.0).collect();
    for i in espacos.iter().rev() { let p = &t[..*i]; if p.contains(['\\', '/']) && (Path::new(p).is_file() || Path::new(&format!("{p}.exe")).is_file()) { return (p.into(), t[i + 1..].trim().into()); } }
    match espacos.first() { Some(i) => (t[..*i].into(), t[i + 1..].trim().into()), None => (t, String::new()) }
}
fn sem_acento(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c }).collect() }

#[derive(Clone, Debug, PartialEq)]
struct Sugestao { comando: String, nome: String, usado: bool }
fn conhecido(c: &str) -> Option<&'static str> { let c = c.to_lowercase(); let c = c.strip_suffix(".exe").unwrap_or(&c); CONHECIDOS.iter().find(|x| x.0 == c).map(|x| x.1) }
fn sugestao(c: &str, usado: bool) -> Sugestao { Sugestao { comando: c.into(), nome: conhecido(c).map_or("", |n| tr(n)).into(), usado } }
/// As pastas e os arquivos que completam o caminho; o comeco fica como a pessoa escreveu.
fn completar(q: &str) -> Vec<Sugestao> {
    let q = q.trim_start_matches('"');
    let Some(i) = q.rfind(['\\', '/']) else { return vec![] };
    let (pasta, resto) = (&q[..=i], q[i + 1..].to_lowercase());
    let mut v: Vec<(bool, String)> = std::fs::read_dir(abrir_nomes(pasta)).into_iter().flatten().flatten().filter_map(|a| {
        use std::os::windows::fs::MetadataExt;
        let n = a.file_name().to_string_lossy().into_owned();
        // Os escondidos so quando chamados pelo nome.
        if !n.to_lowercase().starts_with(&resto) || (resto.is_empty() && a.metadata().is_ok_and(|m| m.file_attributes() & 6 != 0)) { return None; }
        Some((!a.path().is_dir(), n))
    }).collect();
    v.sort_by_key(|x| (x.0, x.1.to_lowercase()));
    v.into_iter().take(CABEM).map(|(arquivo, n)| Sugestao { comando: format!("{pasta}{n}{}", if arquivo { "" } else { "\\" }), nome: String::new(), usado: false }).collect()
}
fn sugerir(q: &str, usados: &[String], programas: &[String]) -> Vec<Sugestao> {
    let q = q.trim_start();
    if q.is_empty() { return usados.iter().take(CABEM).map(|c| sugestao(c, true)).collect(); }
    let (p, limpo) = (q.to_lowercase(), sem_acento(q));
    let mut v: Vec<Sugestao> = usados.iter().filter(|u| u.to_lowercase().starts_with(&p)).take(3).map(|c| sugestao(c, true)).collect();
    if q.contains(['\\', '/']) && !q.contains("://") { v.extend(completar(q)); }
    else {
        v.extend(CONHECIDOS.iter().filter(|c| c.0.starts_with(&p)).map(|c| sugestao(c.0, false)));
        v.extend(CONHECIDOS.iter().filter(|c| [sem_acento(c.1), sem_acento(tr(c.1))].iter().any(|n| n.split(' ').any(|x| x.starts_with(&limpo)) || n.starts_with(&limpo))).map(|c| sugestao(c.0, false)));
        if p.len() > 1 { v.extend(programas.iter().filter(|x| x.starts_with(&p)).map(|c| sugestao(c, false))); }
    }
    let mut ja = HashSet::new();
    v.retain(|s| ja.insert(s.comando.to_lowercase().trim_end_matches(".exe").trim_end_matches('\\').to_string()));
    v.truncate(CABEM);
    v
}
/// Os programas que atendem so pelo nome: os das pastas do sistema e os que se registraram.
fn programas() -> Vec<String> {
    let mut v = HashSet::new();
    for p in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) { for a in std::fs::read_dir(p).into_iter().flatten().flatten() { let n = a.file_name().to_string_lossy().to_lowercase(); if let Some(n) = n.strip_suffix(".exe") { v.insert(n.to_string()); } } }
    for raiz in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] { unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(raiz, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths"), None, KEY_READ, &mut k) != ERROR_SUCCESS { continue; }
        for i in 0.. { let (mut b, mut n) = ([0u16; 260], 260); if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS { break; } let t = de_largo(&b).to_lowercase(); if let Some(t) = t.strip_suffix(".exe") { v.insert(t.to_string()); } }
        let _ = RegCloseKey(k);
    } }
    let mut v: Vec<String> = v.into_iter().collect();
    v.sort();
    v
}
/// O arquivo por tras do comando, para o icone.
fn arquivo_de(c: &str) -> Option<String> {
    let a = separar(c).0;
    if a.contains(['\\', '/']) { return Path::new(&a).exists().then(|| a.replace('/', "\\").trim_end_matches('\\').to_string()).map(|a| if a.ends_with(':') { a + "\\" } else { a }); }
    let nome = if a.contains('.') { a } else { a + ".exe" };
    let mut b = [0u16; 1024];
    if unsafe { windows::Win32::Storage::FileSystem::SearchPathW(None, &HSTRING::from(nome.as_str()), None, Some(&mut b), None) } > 0 { return Some(de_largo(&b)); }
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| texto_do_registro(r, &format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{nome}"), "")).map(|t| t.trim_matches('"').to_string()).filter(|t| Path::new(t).exists())
}
fn texto_do_registro(raiz: HKEY, chave: &str, nome: &str) -> Option<String> { let (mut b, mut n) = ([0u16; 1024], 2048u32); unsafe { RegGetValueW(raiz, &HSTRING::from(chave), &HSTRING::from(nome), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.is_ok().then(|| de_largo(&b)) }

/// A mesma lista do Executar do Windows: o que foi usado la aparece aqui, e o contrario.
fn usados() -> Vec<String> { texto_do_registro(HKEY_CURRENT_USER, MRU, "MRUList").unwrap_or_default().chars().filter_map(|l| texto_do_registro(HKEY_CURRENT_USER, MRU, &l.to_string())).map(|t| t.strip_suffix("\\1").map(str::to_string).unwrap_or(t)).collect() }
/// A letra que guarda este comando e a ordem nova: ela na frente. Com as 26 cheias, a mais antiga da lugar.
fn na_ordem(ordem: &str, igual: Option<char>) -> (char, String) {
    let l = igual.or_else(|| ('a'..='z').find(|l| !ordem.contains(*l))).or_else(|| ordem.chars().last()).unwrap_or('a');
    (l, std::iter::once(l).chain(ordem.chars().filter(|c| *c != l)).collect())
}
fn lembrar(c: &str) {
    if TESTE.load(SeqCst) { return; }
    let ordem = texto_do_registro(HKEY_CURRENT_USER, MRU, "MRUList").unwrap_or_default();
    let igual = ordem.chars().find(|l| texto_do_registro(HKEY_CURRENT_USER, MRU, &l.to_string()).is_some_and(|t| t.trim_end_matches("\\1").eq_ignore_ascii_case(c)));
    let (l, ordem) = na_ordem(&ordem, igual);
    for (nome, v) in [(l.to_string(), format!("{c}\\1")), ("MRUList".into(), ordem)] { let v = largo(&v); unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(MRU), &HSTRING::from(nome), REG_SZ.0, Some(v.as_ptr() as *const _), v.len() as u32 * 2); } }
}
/// Vazio: abriu.
fn rodar(c: &str, admin: bool) -> String {
    let (a, resto) = separar(c);
    if !admin && resto.is_empty() && crate::casco::abrir_o_nosso(&a) { return String::new(); }
    if !admin && resto.is_empty() && crate::com_qual::sem_programa(&a) { crate::casco::abrir_no_windows(&a); return String::new(); }
    let casa = std::env::var("USERPROFILE").unwrap_or_default();
    let (fa, fr, fc) = (largo(&a), largo(&resto), largo(&casa));
    unsafe {
        crate::files::alheias::esperar_nova();
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: if admin { w!("runas") } else { PCWSTR::null() }, lpFile: PCWSTR(fa.as_ptr()), lpParameters: PCWSTR(fr.as_ptr()), lpDirectory: PCWSTR(fc.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        let Err(e) = crate::sozinho::com_socorro(&a, || ShellExecuteExW(&mut i)) else { return String::new() };
        match WIN32_ERROR(e.code().0 as u32 & 0xFFFF) {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => trf("Não achei “{0}”. Confira se o nome está certo.", &[&a]),
            ERROR_CANCELLED => tr("Cancelado: o programa não foi aberto.").into(),
            ERROR_ACCESS_DENIED => trf("Sem permissão para abrir “{0}”.", &[&a]),
            ERROR_NO_ASSOCIATION => trf("Nenhum programa abre “{0}”.", &[&a]),
            _ => e.message().trim().to_string(),
        }
    }
}

// ---- A janela ----

const LARGURA: f32 = 580.0;
const BORDA: f32 = 14.0;
const CAMPO: f32 = 46.0;
const LINHA: f32 = 40.0;
const RODAPE: f32 = 54.0;
const PRONTOS: u32 = WM_APP + 1;
const ICONE: u32 = WM_APP + 2;
const ABRIU: u32 = WM_APP + 3;
const MUDOU: u32 = WM_APP + 4;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Toque { Linha(usize), Abrir, Admin }
struct Caixa { h: isize, campo: isize, letra: isize, fundo: isize, tela: Tela, claro: bool, k: f32, digitado: String, texto: String, lista: Vec<Sugestao>, usados: Vec<String>, programas: Vec<String>, escolhida: Option<usize>, sobre: Option<Toque>, erro: String, abrindo: bool, mexendo: bool, icones: HashMap<String, Option<ID2D1Bitmap>>, oficina: Option<Sender<casco::Pedido>> }
static CAIXA: AtomicIsize = AtomicIsize::new(0);
fn alca(h: isize) -> HWND { HWND(h as *mut _) }
unsafe fn dela<'a>() -> Option<&'a mut Caixa> { unsafe { (CAIXA.load(SeqCst) as *mut Caixa).as_mut() } }
fn cor_do_campo(claro: bool) -> u32 { if claro { 0xFFFFFF } else { 0x343437 } }

impl Caixa {
    fn alto(&self) -> f32 { BORDA + CAMPO + if self.lista.is_empty() { 0.0 } else { 8.0 + self.lista.len() as f32 * LINHA } + RODAPE }
    fn montar(&self, pinta: bool, campo: bool) -> Vec<(Area, Toque)> {
        let (d, t) = (&self.tela, tema(self.claro));
        let mut r = vec![];
        let em = |q| self.sobre == Some(q);
        let c = area(BORDA, BORDA, LARGURA - BORDA * 2.0, CAMPO);
        if pinta {
            d.cheio(c, 11.0, tinta(0xFF000000 | cor_do_campo(self.claro)));
            d.contorno(c, 11.0, if self.erro.is_empty() { t.destaque } else { tinta(0xFFE0383E) }, 1.5);
            d.simbolo("\u{E756}", area(c.x + 10.0, c.y, 28.0, c.h), 17.0, t.fraco);
            if campo { d.texto(if self.texto.is_empty() { tr("Programa, pasta, arquivo ou endereço") } else { &self.texto }, area(c.x + 48.0, c.y, c.w - 60.0, c.h), 16.0, false, Lado::Esq, if self.texto.is_empty() { t.fraco } else { t.texto }); }
        }
        let mut y = c.y + c.h + 8.0;
        for (n, s) in self.lista.iter().enumerate() {
            let a = area(BORDA, y, LARGURA - BORDA * 2.0, LINHA);
            if pinta {
                let aqui = self.escolhida == Some(n);
                if aqui { d.cheio(a, 9.0, t.destaque); } else if em(Toque::Linha(n)) { d.cheio(a, 9.0, t.sobre); }
                let q = area(a.x + 12.0, a.y + 9.0, 22.0, 22.0);
                match self.icones.get(&s.comando) { Some(Some(b)) => d.por(b, q, 1.0), _ => d.colorido(PROGRAMAS, q) }
                let (cor, fraca) = if aqui { (BRANCO, tinta(0xC0FFFFFF)) } else { (t.texto, t.fraco) };
                let dir = a.x + a.w - 12.0;
                let nota = if s.usado { tr("recente") } else { "" };
                let w = if nota.is_empty() { 0.0 } else { d.medida(nota, 11.5, false).ceil() + 12.0 };
                if !nota.is_empty() { d.texto(nota, area(dir - w, a.y, w, a.h), 11.5, false, Lado::Dir, fraca); }
                let x = a.x + 48.0;
                if s.nome.is_empty() { d.texto(&s.comando, area(x, a.y, dir - w - x, a.h), 13.5, false, Lado::Esq, cor); }
                else { let m = d.medida(&s.nome, 13.5, false).ceil().min(300.0); d.texto(&s.nome, area(x, a.y, m + 2.0, a.h), 13.5, false, Lado::Esq, cor); d.texto(&s.comando, area(x + m + 12.0, a.y, (dir - w - x - m - 12.0).max(0.0), a.h), 12.0, false, Lado::Esq, fraca); }
            }
            r.push((a, Toque::Linha(n)));
            y += LINHA;
        }
        let y = self.alto() - RODAPE + 11.0;
        let mut dir = LARGURA - BORDA;
        for (texto, q, cheio) in [(tr("Abrir"), Toque::Abrir, true), (tr("Como administrador"), Toque::Admin, false)] {
            let w = d.medida(texto, 13.0, false).ceil() + 32.0;
            let b = area(dir - w, y, w, 32.0);
            if pinta {
                let serve = !self.texto.trim().is_empty() && !self.abrindo;
                d.cheio(b, 9.0, if cheio && serve { t.destaque } else { t.sobre });
                if em(q) && serve { d.cheio(b, 9.0, if cheio { tinta(0x30FFFFFF) } else { t.sobre }); }
                d.texto(texto, b, 13.0, false, Lado::Meio, if !serve { t.fraco } else if cheio { BRANCO } else { t.texto });
            }
            r.push((b, q));
            dir -= w + 8.0;
        }
        if pinta {
            let (texto, cor) = if !self.erro.is_empty() { (self.erro.as_str(), tinta(if self.claro { 0xFFC42B1C } else { 0xFFFF8A80 })) } else if self.abrindo { (tr("Abrindo…"), t.fraco) } else if self.texto.is_empty() { (tr("Programa, pasta, arquivo ou endereço"), t.fraco) } else { ("", t.fraco) };
            let a = area(BORDA + 4.0, y, dir - BORDA - 12.0, 32.0);
            if d.medida(texto, 12.0, false) <= a.w { d.texto(texto, a, 12.0, false, Lado::Esq, cor); }
            else { for (i, l) in d.quebrar(texto, a.w - 4.0, 12.0).iter().enumerate() { d.texto(l, area(a.x, a.y - 1.0 + i as f32 * 16.0, a.w, 17.0), 12.0, false, Lado::Esq, cor); } }
        }
        r
    }
    fn refazer_lista(&mut self) {
        self.lista = sugerir(&self.digitado, &self.usados, &self.programas);
        self.escolhida = None;
        for s in &self.lista { if self.icones.contains_key(&s.comando) { continue; } self.icones.insert(s.comando.clone(), None); if let (Some(o), Some(a)) = (&self.oficina, arquivo_de(&s.comando)) { let _ = o.send(casco::Pedido { janela: self.h, chave: s.comando.clone(), caminho: a, px: (22.0 * self.k).ceil() as i32, miniatura: false, nuvem: false }); } }
    }
}
/// A lista cresce para baixo, com o campo parado; so sobe o que faltar para caber na tela.
unsafe fn ajeitar(c: &Caixa) {
    unsafe {
        let (h, a) = (alca(c.h), (c.alto() * c.k).ceil() as i32);
        let (mut r, t) = (RECT::default(), crate::info::livre(h));
        let _ = GetWindowRect(h, &mut r);
        let y = r.top.min(t.bottom.max(r.bottom) - a).max(t.top.min(r.top));
        let _ = SetWindowPos(h, None, r.left, y, (LARGURA * c.k).ceil() as i32, a, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = InvalidateRect(Some(h), None, false);
    }
}
/// Poe no campo sem refazer a lista.
unsafe fn escrever(t: &str) { unsafe { let Some(c) = dela() else { return }; (c.mexendo, c.texto) = (true, t.into()); let campo = alca(c.campo); let _ = SetWindowTextW(campo, &HSTRING::from(t)); let n = t.encode_utf16().count(); SendMessageW(campo, EM_SETSEL, Some(WPARAM(n)), Some(LPARAM(n as isize))); if let Some(c) = dela() { c.mexendo = false; } } }

pub unsafe fn abrir() {
    unsafe {
        // Quem cuida do computador pode ter proibido.
        if numero(r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer", "NoRun") == Some(1) { return; }
        if let Some(c) = dela() { let _ = SetForegroundWindow(alca(c.h)); let _ = SetFocus(Some(alca(c.campo))); SendMessageW(alca(c.campo), EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return; }
        let Ok(eu) = GetModuleHandleW(None) else { return };
        let classe = if TESTE.load(SeqCst) { w!("MacDesk.Executar.Teste") } else { w!("MacDesk.Executar") };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: classe, ..Default::default() });
        let m = crate::snap::tomada::principal();
        let (k, claro) = (m.k, tema_claro());
        let Ok(tela) = Tela::nova(false) else { return };
        let mut c = Caixa { h: 0, campo: 0, letra: 0, fundo: 0, tela, claro, k, digitado: String::new(), texto: String::new(), lista: vec![], usados: usados(), programas: vec![], escolhida: None, sobre: None, erro: String::new(), abrindo: false, mexendo: false, icones: HashMap::new(), oficina: None };
        c.lista = sugerir("", &c.usados, &[]);
        let (l, a) = ((LARGURA * k).ceil() as i32, (c.alto() * k).ceil() as i32);
        let (x, y) = crate::snap::tomada::no_meio(m.livre, l, a, 0);
        let Ok(h) = CreateWindowExW(WS_EX_APPWINDOW, classe, &HSTRING::from(tr("Executar")), WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, x, y, l, a, None, None, Some(eu.into()), None) else { return };
        let letra = CreateFontW(-(16.0 * k) as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Text"));
        let alto = (23.0 * k) as i32;
        let Ok(campo) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32), ((BORDA + 48.0) * k) as i32, (BORDA * k) as i32 + ((CAMPO * k) as i32 - alto) / 2, ((LARGURA - BORDA * 2.0 - 60.0) * k) as i32, alto, Some(h), None, Some(eu.into()), None) else { let _ = DestroyWindow(h); return };
        SendMessageW(campo, WM_SETFONT, Some(WPARAM(letra.0 as usize)), None);
        let _ = SetWindowSubclass(campo, Some(do_campo), 1, 0);
        let f = cor_do_campo(claro);
        (c.h, c.campo, c.letra, c.fundo) = (h.0 as isize, campo.0 as isize, letra.0 as isize, CreateSolidBrush(COLORREF((f & 255) << 16 | f & 0xFF00 | f >> 16)).0 as isize);
        c.oficina = Some(casco::oficina(h, ICONE));
        c.refazer_lista();
        CAIXA.store(Box::into_raw(Box::new(c)) as isize, SeqCst);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(!claro) as *const _ as *const _, 4);
        crate::tela::sem_borda(h);
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4);
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(campo));
        let h = h.0 as isize;
        // Ler as pastas do sistema leva um instante: a janela nao espera.
        casco::em_outra_linha(move || { let p = Box::into_raw(Box::new(programas())); if PostMessageW(Some(alca(h)), PRONTOS, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } });
    }
}
unsafe fn tocar(q: Toque) {
    unsafe {
        let Some(c) = dela() else { return };
        if c.abrindo { return; }
        if let Toque::Linha(n) = q {
            let Some(s) = c.lista.get(n).cloned() else { return };
            escrever(&s.comando);
            // Uma pasta que so completa o caminho abre a lista dela; o resto ja abre.
            if s.comando.ends_with('\\') && !s.usado { if let Some(c) = dela() { c.digitado = s.comando; c.refazer_lista(); ajeitar(c); let _ = SetFocus(Some(alca(c.campo))); } return; }
        }
        let Some(c) = dela() else { return };
        let t = c.texto.trim().to_string();
        if t.is_empty() { return; }
        (c.abrindo, c.erro) = (true, String::new());
        let _ = InvalidateRect(Some(alca(c.h)), None, false);
        let h = c.h;
        casco::em_outra_linha(move || { let r = Box::into_raw(Box::new((rodar(&t, q == Toque::Admin), t))); if PostMessageW(Some(alca(h)), ABRIU, WPARAM(0), LPARAM(r as isize)).is_err() { drop(Box::from_raw(r)); } });
    }
}
unsafe extern "system" fn do_campo(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let tecla = |v: VIRTUAL_KEY| GetKeyState(v.0 as i32) < 0;
        match m {
            WM_KEYDOWN => {
                let Some(c) = dela() else { return DefSubclassProc(h, m, w, l) };
                match VIRTUAL_KEY(w.0 as u16) {
                    // O Enter que ja vinha apertado nao vale.
                    VK_RETURN => { if l.0 & 0x4000_0000 == 0 { tocar(if tecla(VK_CONTROL) && tecla(VK_SHIFT) { Toque::Admin } else { Toque::Abrir }); } return LRESULT(0); }
                    VK_ESCAPE => { let _ = PostMessageW(Some(alca(c.h)), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0); }
                    t @ (VK_DOWN | VK_UP) => {
                        let n = c.lista.len();
                        if n == 0 { return LRESULT(0); }
                        // Uma volta passa pelo que a pessoa escreveu.
                        c.escolhida = match (c.escolhida, t == VK_DOWN) { (None, true) => Some(0), (None, false) => Some(n - 1), (Some(i), true) => (i + 1 < n).then_some(i + 1), (Some(i), false) => i.checked_sub(1) };
                        let texto = c.escolhida.map_or_else(|| c.digitado.clone(), |i| c.lista[i].comando.clone());
                        c.erro.clear();
                        let _ = InvalidateRect(Some(alca(c.h)), None, false);
                        escrever(&texto);
                        return LRESULT(0);
                    }
                    VK_TAB => { if let Some(s) = c.lista.get(c.escolhida.unwrap_or(0)).cloned() { escrever(&s.comando); if let Some(c) = dela() { c.digitado = s.comando; c.refazer_lista(); ajeitar(c); } } return LRESULT(0); }
                    VK_A if tecla(VK_CONTROL) => { SendMessageW(h, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0); }
                    _ => {}
                }
            }
            // O campo do Windows apitaria nestas.
            WM_CHAR if [1, 9, 10, 13, 27].contains(&w.0) => return LRESULT(0),
            _ => {}
        }
        DefSubclassProc(h, m, w, l)
    }
}
unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        // Sem a moldura do Windows, mas com a sombra dela.
        if m == WM_NCCALCSIZE && w.0 != 0 { return LRESULT(0); }
        if m == WM_NCACTIVATE { return LRESULT(1); }
        let Some(c) = dela().filter(|c| c.h == h.0 as isize) else { return DefWindowProcW(h, m, w, l) };
        let achar = |c: &Caixa| { let (x, y) = ((l.0 as i16) as f32 / c.k, ((l.0 >> 16) as i16) as f32 / c.k); c.montar(false, false).into_iter().find(|a| a.0.tem(x, y)).map(|a| a.1) };
        match m {
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let meu = CreateCompatibleDC(Some(dc));
                if let Some((b, _)) = quadro(dc, r.right.max(1), r.bottom.max(1)) {
                    let antes = SelectObject(meu, b.into());
                    let _ = c.tela.pintar(meu, r.right, r.bottom, c.k, tinta(if c.claro { 0xFFEBEBEE } else { 0xFF252527 }), || { c.montar(true, false); });
                    let _ = BitBlt(dc, 0, 0, r.right, r.bottom, Some(meu), 0, 0, SRCCOPY);
                    SelectObject(meu, antes);
                    let _ = DeleteObject(b.into());
                }
                let _ = DeleteDC(meu);
                let _ = EndPaint(h, &p);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_CTLCOLOREDIT => { let dc = HDC(w.0 as *mut _); let f = cor_do_campo(c.claro); SetTextColor(dc, COLORREF(if c.claro { 0x1F1D1D } else { 0xFFFFFF })); SetBkColor(dc, COLORREF((f & 255) << 16 | f & 0xFF00 | f >> 16)); return LRESULT(c.fundo); }
            // O aviso chega no meio da escrita: a resposta espera a vez.
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE && !c.mexendo => { let _ = PostMessageW(Some(h), MUDOU, WPARAM(0), LPARAM(0)); }
            MUDOU => {
                let mut b = [0u16; 2048];
                GetWindowTextW(alca(c.campo), &mut b);
                let t = de_largo(&b);
                if t != c.texto { (c.digitado, c.texto, c.erro) = (t.clone(), t, String::new()); c.refazer_lista(); ajeitar(c); }
            }
            PRONTOS => { c.programas = *Box::from_raw(l.0 as *mut Vec<String>); if !c.digitado.is_empty() && c.escolhida.is_none() { c.refazer_lista(); ajeitar(c); } }
            ICONE => { let f = Box::from_raw(l.0 as *mut casco::Chegada); if f.w > 0 { let b = c.tela.imagem(f.w, f.h, &f.pontos); c.icones.insert(f.chave, b); let _ = InvalidateRect(Some(h), None, false); } }
            ABRIU => {
                let (erro, t) = *Box::from_raw(l.0 as *mut (String, String));
                if erro.is_empty() { lembrar(&t); let _ = DestroyWindow(h); return LRESULT(0); }
                (c.abrindo, c.erro) = (false, erro);
                let _ = InvalidateRect(Some(h), None, false);
                let _ = SetForegroundWindow(h);
                let _ = SetFocus(Some(alca(c.campo)));
            }
            WM_SETFOCUS => { let _ = SetFocus(Some(alca(c.campo))); }
            WM_MOUSEMOVE => { let q = achar(c); if q != c.sobre { c.sobre = q; let _ = InvalidateRect(Some(h), None, false); } let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
            WM_MOUSELEAVE => if c.sobre.take().is_some() { let _ = InvalidateRect(Some(h), None, false); },
            WM_LBUTTONDOWN => if achar(c).is_none() { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); let _ = SetFocus(dela().map(|c| alca(c.campo))); },
            WM_LBUTTONUP => if let Some(q) = achar(c) { tocar(q); },
            WM_CLOSE => { let _ = DestroyWindow(h); }
            WM_NCDESTROY => { let p = CAIXA.swap(0, SeqCst) as *mut Caixa; if !p.is_null() { let c = Box::from_raw(p); let _ = DeleteObject(HGDIOBJ(c.letra as *mut _)); let _ = DeleteObject(HGDIOBJ(c.fundo as *mut _)); } }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
/// Para as fotos: o que apareceria ao digitar isto.
pub fn foto(arquivo: &str, digitado: &str, erro: &str, claro: bool) -> windows::core::Result<()> {
    let mut c = Caixa { h: 0, campo: 0, letra: 0, fundo: 0, tela: Tela::nova(false)?, claro, k: 1.0, digitado: digitado.into(), texto: digitado.into(), lista: vec![], usados: vec!["mmsys.cpl".into(), "%appdata%".into(), "cmd".into(), "calc".into()], programas: programas(), escolhida: None, sobre: None, erro: erro.into(), abrindo: false, mexendo: false, icones: HashMap::new(), oficina: None };
    c.refazer_lista();
    if erro.is_empty() && !digitado.is_empty() { c.escolhida = Some(0); }
    for s in &c.lista { let b = arquivo_de(&s.comando).and_then(|a| casco::miniatura(&a, 44)).and_then(|(w, h, p)| c.tela.imagem(w, h, &p)); c.icones.insert(s.comando.clone(), b); }
    foto_bmp(arquivo, (LARGURA * 1.4) as i32, (c.alto() * 1.4) as i32, |dc, a, b| { let _ = c.tela.pintar(dc, a, b, 1.4, tinta(if claro { 0xFFEBEBEE } else { 0xFF252527 }), || { c.montar(true, true); }); })
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn entender() {
        let r = std::env::var("SystemRoot").unwrap();
        let s = |t: &str| { let (a, b) = separar(t); (a, b) };
        assert_eq!(s("  calc "), ("calc".into(), "".into()));
        assert_eq!(s("cmd /k dir"), ("cmd".into(), "/k dir".into()));
        assert_eq!(s("%SystemRoot%"), (r.clone(), "".into()));
        assert_eq!(s(r#""C:\a b\c.exe" -x "y z""#), (r"C:\a b\c.exe".into(), r#"-x "y z""#.into()));
        assert_eq!(s("https://a.b/c d"), ("https://a.b/c d".into(), "".into()));
        assert_eq!(s("ms-settings:display").0, "ms-settings:display");
        // Com espaco no caminho e sem aspas: nunca o pedaco curto.
        let b = std::env::temp_dir().join(format!("MacDesk exec {}", std::process::id()));
        std::fs::create_dir_all(&b).unwrap();
        for n in ["um.exe", "um dois.exe"] { std::fs::write(b.join(n), "").unwrap(); }
        let p = |n: &str| b.join(n).display().to_string();
        assert_eq!(s(&format!("{} -v 1", p("um dois.exe"))), (p("um dois.exe"), "-v 1".into()));
        assert_eq!(s(&format!("{} -v", p("um dois"))), (p("um dois"), "-v".into()));
        std::fs::remove_dir_all(&b).unwrap();
        // O que nao existe vira um recado, sem janela do Windows.
        assert!(rodar("isto-nao-existe-zz", false).starts_with("Não achei"));
    }
    #[test] fn sugestoes_e_recentes() {
        let u = ["cmd".to_string(), "%temp%".into()];
        assert_eq!(sugerir("", &u, &[]).len(), 2);
        assert_eq!(sugerir("cal", &u, &["calc".into(), "calibre".into()]).iter().map(|s| s.comando.as_str()).collect::<Vec<_>>(), ["calc", "calibre"]);
        // Pelo nome em portugues, com ou sem acento, e sem repetir o recente.
        assert_eq!(sugerir("servicos", &u, &[])[0].comando, "services.msc");
        assert_eq!(sugerir("CM", &u, &["cmd".into()]).iter().filter(|s| s.comando == "cmd").count(), 1);
        let v = sugerir(r"%SystemRoot%\sys", &u, &[]);
        assert!(v.iter().any(|s| s.comando.eq_ignore_ascii_case(r"%SystemRoot%\System32\")), "{v:?}");
        assert!(arquivo_de("notepad").is_some() && arquivo_de("%SystemRoot%").is_some() && arquivo_de("nada-disso").is_none());
        assert!(programas().contains(&"cmd".into()));
        assert_eq!(na_ordem("cab", None), ('d', "dcab".into()));
        assert_eq!(na_ordem("cab", Some('b')), ('b', "bca".into()));
        assert_eq!(na_ordem("zyxwvutsrqponmlkjihgfedcba", None).0, 'a');
    }
}
