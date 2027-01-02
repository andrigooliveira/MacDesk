//! O que so o Windows sabe fazer com arquivos: icones, miniaturas, menu dos programas, arrastar, copiar, renomear e a Lixeira.
use crate::idioma::{tr, trf};
use crate::ajustes::largo;
use crate::itens::LIXEIRA;
use crate::tela::quadro;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::IDropTarget;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HSTRING, Interface, PCSTR, PCWSTR, Result};

pub fn item(caminho: &str) -> Result<IShellItem> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(caminho), None) } }
pub fn nome_de(caminho: &str) -> Option<String> { unsafe { let p = item(caminho).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s } }
pub fn pasta_conhecida(id: &GUID) -> Option<String> { unsafe { let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s } }
pub fn pastas() -> Vec<String> { [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(pasta_conhecida).collect() }
pub fn pastas_de_imagens() -> Vec<String> { [FOLDERID_Pictures, FOLDERID_Downloads].iter().filter_map(pasta_conhecida).collect() }

/// Varios itens juntos, mesmo de pastas diferentes.
pub fn conjunto(caminhos: &[String]) -> Result<IShellItemArray> {
    unsafe {
        let mut ids: Vec<*const ITEMIDLIST> = vec![];
        for c in caminhos { let mut p = std::ptr::null_mut(); if SHParseDisplayName(&HSTRING::from(c.as_str()), None, &mut p, 0, None).is_ok() { ids.push(p); } }
        let r = SHCreateShellItemArrayFromIDLists(&ids);
        for i in ids { CoTaskMemFree(Some(i as *const _)); }
        r
    }
}
pub fn dados(caminhos: &[String]) -> Result<IDataObject> { unsafe { conjunto(caminhos)?.BindToHandler(None, &BHID_DataObject) } }
pub fn menu_de(caminhos: &[String]) -> Result<IContextMenu> { unsafe { conjunto(caminhos)?.BindToHandler(None, &BHID_SFUIObject) } }
pub fn menu_do_fundo(h: HWND, pasta: &str) -> Result<IContextMenu> { unsafe { item(pasta)?.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject)?.CreateViewObject(h) } }
/// Quem recebe o que for solto neste item: uma pasta, a Lixeira ou um programa. Um texto, por exemplo, nao recebe nada.
pub fn alvo(caminho: &str) -> Result<IDropTarget> { unsafe { item(caminho)?.BindToHandler(None, &BHID_SFUIObject) } }

/// O Windows so faz um menu para itens da mesma pasta, e a area de trabalho junta duas.
pub fn grupos(caminhos: &[String]) -> Vec<Vec<String>> {
    let pai = |c: &str| Path::new(c).parent().map(|p| p.display().to_string().to_lowercase());
    let mut v: Vec<Vec<String>> = vec![];
    for c in caminhos { match v.iter_mut().find(|g| pai(&g[0]) == pai(c)) { Some(g) => g.push(c.clone()), None => v.push(vec![c.clone()]) } }
    v
}
/// Todos de uma vez na area de transferencia, de quantas pastas forem.
pub fn copiar(caminhos: &[String], recorta: bool) -> Result<()> {
    use windows::Win32::System::{DataExchange::RegisterClipboardFormatW, Memory::*, Ole::OleSetClipboard};
    unsafe {
        let d = dados(caminhos)?;
        let g = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        let p = GlobalLock(g) as *mut u32;
        if !p.is_null() { *p = if recorta { 2 } else { 5 }; let _ = GlobalUnlock(g); }
        let f = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        d.SetData(&f, &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, pUnkForRelease: std::mem::ManuallyDrop::new(None) }, true)?;
        OleSetClipboard(&d)
    }
}

/// Como se tivesse sido solto na pasta: o Windows copia ou move, pergunta e guarda como desfazer.
pub fn entregar(d: &IDataObject, pasta: &str, recorta: bool) -> Result<()> {
    use windows::Win32::System::{Ole::*, SystemServices::*};
    unsafe {
        let a = alvo(pasta)?;
        let (t, p) = (MK_LBUTTON | if recorta { MK_SHIFT } else { MK_CONTROL }, POINTL::default());
        let todos = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut f = todos;
        a.DragEnter(d, t, p, &mut f)?;
        if f == DROPEFFECT_NONE { let _ = a.DragLeave(); return Err(E_NOTIMPL.into()); }
        f = todos;
        a.Drop(d, t, p, &mut f)
    }
}
/// Os arquivos de verdade que ha aqui. None: ha algo sem lugar no disco, como o que esta num celular ou dentro de um zip.
pub fn caminhos_de(d: &IDataObject) -> Option<Vec<String>> {
    unsafe {
        let v: IShellItemArray = SHCreateShellItemArrayFromDataObject(d).ok()?;
        let r: Option<Vec<String>> = (0..v.GetCount().ok()?).map(|n| { let p = v.GetItemAt(n).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s.filter(|c| std::fs::symlink_metadata(c).is_ok()) }).collect();
        r.filter(|r| !r.is_empty())
    }
}
/// O que esta na area de transferencia, e se foi recortado.
pub fn copiados() -> Result<(IDataObject, bool)> {
    use windows::Win32::System::{DataExchange::RegisterClipboardFormatW, Memory::*, Ole::*};
    unsafe {
        let d = OleGetClipboard()?;
        let f = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let mut recorta = false;
        if let Ok(mut m) = d.GetData(&f) { let p = GlobalLock(m.u.hGlobal) as *const u32; if !p.is_null() { recorta = *p & 2 != 0; let _ = GlobalUnlock(m.u.hGlobal); } ReleaseStgMedium(&mut m); }
        Ok((d, recorta))
    }
}
/// So o que nao tem lugar no disco ainda passa pelo Windows.
pub fn colar(pasta: &str) -> Result<()> {
    use crate::{andamento, obra::Obra};
    unsafe {
        let (d, recorta) = copiados()?;
        if let Some(v) = caminhos_de(&d) { andamento::comecar(if recorta { Obra::Mover(pasta.into()) } else { Obra::Copiar(pasta.into()) }, v, recorta); return Ok(()); }
        entregar(&d, pasta, recorta)?;
        // O recortado so se cola uma vez.
        if recorta { let _ = windows::Win32::System::Ole::OleSetClipboard(None); }
        Ok(())
    }
}

/// Uma das opcoes do Windows pelo nome dela, como "undelete". So volta quando terminar, e sem abrir nada.
pub fn ja(m: &IContextMenu, nome: &str) -> Result<()> {
    unsafe {
        let p = CreatePopupMenu()?;
        let r = m.QueryContextMenu(p, 0, 1, 0x7FFF, CMF_NORMAL).ok().and_then(|_| {
            let (a, l) = (format!("{nome}\0"), largo(nome));
            m.InvokeCommand(&CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | 0x100 | 0x400, lpVerb: PCSTR(a.as_ptr()), lpVerbW: PCWSTR(l.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() } as *const _ as *const _)
        });
        let _ = DestroyMenu(p);
        r
    }
}
/// O menu do Windows, com o que os outros programas puseram nele, so para ler: quem desenha e o nosso.
pub struct Nativo { m: IContextMenu, p: HMENU }
impl Drop for Nativo { fn drop(&mut self) { unsafe { let _ = DestroyMenu(self.p); } } }
#[derive(Clone)]
pub struct Cru { pub texto: String, pub ponta: String, pub id: u32, pub verbo: String, pub figura: Option<(u32, u32, Vec<u8>)>, pub inativo: bool, pub marcado: bool, pub sub: Option<Ramo> }
/// Um menu de dentro: qual e em que linha.
#[derive(Clone, Copy)]
pub struct Ramo { h: isize, linha: u32 }
impl Nativo {
    pub fn novo(m: IContextMenu) -> Option<Self> {
        unsafe {
            let n = Nativo { p: CreatePopupMenu().ok()?, m };
            let mais = if GetKeyState(VK_SHIFT.0 as i32) < 0 { CMF_EXTENDEDVERBS } else { 0 };
            n.m.QueryContextMenu(n.p, 0, 1, 0x7FFF, CMF_NORMAL | mais).is_ok().then_some(n)
        }
    }
    pub fn itens(&self) -> Vec<Cru> { self.ler(self.p) }
    pub fn de_dentro(&self, r: Ramo) -> Vec<Cru> {
        unsafe {
            // "Novo", "Abrir com" e "Enviar para" so se enchem quando avisados de que vao abrir.
            let (w, l) = (WPARAM(r.h as usize), LPARAM(r.linha as isize));
            if let Ok(t) = self.m.cast::<IContextMenu3>() { let _ = t.HandleMenuMsg2(WM_INITMENUPOPUP, w, l, None); }
            else if let Ok(t) = self.m.cast::<IContextMenu2>() { let _ = t.HandleMenuMsg(WM_INITMENUPOPUP, w, l); }
            self.ler(HMENU(r.h as *mut _))
        }
    }
    /// Texto vazio: um risco.
    fn ler(&self, p: HMENU) -> Vec<Cru> {
        unsafe {
            (0..GetMenuItemCount(Some(p)).max(0) as u32).filter_map(|linha| {
                let mut b = [0u16; 260];
                let mut n = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING | MIIM_SUBMENU | MIIM_BITMAP, dwTypeData: windows::core::PWSTR(b.as_mut_ptr()), cch: 260, ..Default::default() };
                GetMenuItemInfoW(p, linha, true, &mut n).ok()?;
                let sub = (!n.hSubMenu.is_invalid()).then_some(Ramo { h: n.hSubMenu.0 as isize, linha });
                let mut v = [0u16; 128];
                if sub.is_none() && (1..0x7FFF).contains(&n.wID) && !n.fType.contains(MFT_SEPARATOR) { let _ = self.m.GetCommandString(n.wID as usize - 1, GCS_VERBW, None, windows::core::PSTR(v.as_mut_ptr() as *mut u8), 128); }
                let inteiro = if n.fType.contains(MFT_SEPARATOR) { String::new() } else { crate::ajustes::de_largo(&b) };
                // Desenhado pelo proprio programa, sem texto: nao ha o que mostrar.
                if inteiro.is_empty() && !n.fType.contains(MFT_SEPARATOR) { return None; }
                let (texto, ponta) = inteiro.split_once('\t').map_or((inteiro.as_str(), ""), |p| p);
                // Os numeros pequenos sao desenhos de fechar e minimizar, nao imagens.
                let figura = Some(n.hbmpItem).filter(|f| f.0 as isize > 12 || (f.0 as isize) < -1).and_then(|f| dos_pontos(f)).map(|(w, h, mut v)| { v.chunks_exact_mut(4).for_each(|p| { for c in 0..3 { p[c] = p[c].min(p[3]); } }); (w, h, v) });
                Some(Cru { texto: sem_tecla(texto), ponta: ponta.into(), id: n.wID, verbo: crate::ajustes::de_largo(&v).to_lowercase(), figura, inativo: n.fState.0 & 3 != 0, marcado: n.fState.contains(MFS_CHECKED), sub })
            }).collect()
        }
    }
    pub fn rodar(&self, id: u32, h: HWND, onde: POINT) {
        if id == 0 { return; }
        let n = id as usize - 1;
        unsafe { let _ = self.m.InvokeCommand(&CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: 0x4000 | 0x2000_0000 | 0x0010_0000, hwnd: h, lpVerb: PCSTR(n as *const u8), lpVerbW: PCWSTR(n as *const u16), nShow: SW_SHOWNORMAL.0, ptInvoke: onde, ..Default::default() } as *const _ as *const _); }
    }
}
/// "E&xtrair" vira "Extrair"; "R&&B", "R&B".
fn sem_tecla(t: &str) -> String { t.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&").trim().to_string() }

pub fn em_outra_linha(f: impl FnOnce() + Send + 'static) { std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); f(); CoUninitialize(); }); }
/// Um programa lento para abrir nao pode prender a area de trabalho. Pastas abrem em quem a pessoa escolheu, como o MacFiles.
pub fn abrir(caminho: &str) {
    if !abrir_o_nosso(caminho) { abrir_no_windows(caminho); }
}
/// As Configuracoes que ja temos e a Lixeira. Falso: so o Windows tem.
pub fn abrir_o_nosso(caminho: &str) -> bool {
    if let Some(p) = crate::config::de_endereco(caminho) { return crate::casa::pedir_config(p); }
    if crate::sistema::e_o_painel(caminho) { return crate::casa::pedir_config(Some(crate::config::Pagina::Windows)); }
    (caminho.eq_ignore_ascii_case(LIXEIRA) || caminho.eq_ignore_ascii_case("shell:RecycleBinFolder")) && crate::bar::lixeira::pedir()
}
pub fn abrir_no_windows(caminho: &str) {
    let c = if caminho == LIXEIRA { "shell:RecycleBinFolder".to_string() } else if caminho.starts_with("::") { format!("shell:{caminho}") } else { caminho.to_string() };
    em_outra_linha(move || unsafe {
        if let Some(p) = crate::sozinho::e_pasta(&c) { return crate::casa::pasta_de_dentro(&p); }
        if sem_destino(&c) { return falhou(&c, &ERROR_FILE_NOT_FOUND.to_hresult().into()); }
        // O Windows diria que abriu e mostraria a pergunta dele.
        if crate::com_qual::sem_programa(&c) { return if crate::view::arquivos::serve(&c) { crate::casa::abrir_no_view(&c) } else { crate::com_qual::perguntar(&c) }; }
        crate::files::alheias::esperar_nova();
        let (a, d) = (largo(&c), largo(&Path::new(&c).parent().map(|p| p.display().to_string()).unwrap_or_default()));
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpFile: PCWSTR(a.as_ptr()), lpDirectory: PCWSTR(d.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        if let Err(e) = crate::sozinho::com_socorro(&c, || ShellExecuteExW(&mut i)) { falhou(&c, &e); }
    });
}
/// Um atalho cujo arquivo sumiu. O Windows procura por varios segundos antes de desistir; aqui ele tem meio segundo para achar para onde foi.
fn sem_destino(c: &str) -> bool {
    if !c.to_ascii_lowercase().ends_with(".lnk") { return false; }
    let Some(alvo) = crate::task::inicio::atalho(c) else { return false };
    // So em discos daqui: uma rede que demora nao e um arquivo que sumiu.
    if alvo.as_bytes().get(1) != Some(&b':') || !matches!(Path::new(&alvo).try_exists(), Ok(false)) { return false; }
    unsafe {
        let Ok(s) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return false };
        let l = largo(c);
        if s.cast::<IPersistFile>().and_then(|p| p.Load(PCWSTR(l.as_ptr()), STGM_READ)).is_err() { return false; }
        // Os do instalador do Windows nao apontam para um arquivo: ele mesmo conserta o programa.
        if s.cast::<IShellLinkDataList>().and_then(|d| d.GetFlags()).is_ok_and(|f| f & SLDF_HAS_DARWINID.0 as u32 != 0) { return false; }
        let _ = s.Resolve(HWND::default(), (SLR_NO_UI.0 | SLR_NOUPDATE.0) as u32 | 500 << 16);
        let mut b = [0u16; 1024];
        s.GetPath(&mut b, std::ptr::null_mut(), 0).is_ok() && matches!(Path::new(&crate::ajustes::de_largo(&b)).try_exists(), Ok(false))
    }
}
/// O que fazer quando o Windows nao abriu.
#[derive(PartialEq, Debug)]
enum Falha { Nada, NoView, AbrirCom, /** O texto do aviso e se vale oferecer outro programa. */ Dizer(String, bool) }
pub fn nao_abriu(nome: &str) -> String { trf("Não foi possível abrir “{0}”", &[&crate::aviso::encurtar(nome)]) }
/// https:, shell:, ms-settings:. Uma letra so e um disco.
fn e_endereco(c: &str) -> bool { c.find(':').is_some_and(|i| i > 1 && c[..i].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))) }
/// `alvo`: o que um atalho abre ou, sem atalho, o proprio caminho. Os dois ultimos: se cada um existe.
fn entender_falha(erro: WIN32_ERROR, mensagem: &str, c: &str, alvo: &str, ha: bool, ha_alvo: bool) -> Falha {
    let dizer = |t: &str| Falha::Dizer(t.into(), false);
    let sem_ele = matches!(erro, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND);
    // Para um atalho sem destino o Windows tambem diz "cancelado".
    if erro == ERROR_CANCELLED && (c == alvo || ha_alvo || !ha) { return Falha::Nada; }
    if e_endereco(c) {
        if c.to_ascii_lowercase().starts_with("shell:appsfolder") && sem_ele { return dizer(tr("O aplicativo não está mais instalado.")); }
        if sem_ele || erro == ERROR_NO_ASSOCIATION { return dizer(tr("Nenhum programa instalado abre este endereço.")); }
    } else {
        if !ha { return dizer(tr("O arquivo foi movido, renomeado ou apagado.")); }
        if !ha_alvo { return dizer(tr("O arquivo deste atalho foi movido, renomeado ou apagado.")); }
    }
    if erro == ERROR_ACCESS_DENIED { return dizer(tr("Você não tem permissão para abrir este arquivo.")); }
    let ext = Path::new(alvo).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let documento = !e_endereco(c) && !["exe", "com", "bat", "cmd", "msi", "scr", "lnk", "url"].contains(&ext.as_str()) && !Path::new(alvo).is_dir();
    // O arquivo esta la: o que o Windows nao achou e o programa dele.
    if documento && (sem_ele || erro == ERROR_NO_ASSOCIATION) { return if crate::view::arquivos::serve(alvo) { Falha::NoView } else { Falha::AbrirCom }; }
    let m = mensagem.split_whitespace().collect::<Vec<_>>().join(" ").replace("%1", &trf("“{0}”", &[&crate::aviso::encurtar(&crate::obra::nome(alvo))]));
    Falha::Dizer(if m.is_empty() { tr("O Windows não informou o motivo.").into() } else { m }, documento)
}
/// Para um nome solto, como "taskmgr", ou um verbo: o que o Windows disse, no nosso aviso.
pub fn avisar_falha(c: &str, e: &windows::core::Error) {
    if e.code() != ERROR_CANCELLED.to_hresult() { crate::aviso::mostrar(&nao_abriu(&crate::obra::nome(c)), e.message().trim(), vec![crate::aviso::fecha("OK")]); }
}
fn falhou(c: &str, e: &windows::core::Error) {
    let n = e.code().0 as u32;
    let erro = WIN32_ERROR(if n >> 16 == 0x8007 { n & 0xFFFF } else { n });
    // Sem acesso a pasta nao se sabe: so some o que o Windows diz que nao existe.
    let ha = |c: &str| !matches!(Path::new(c).try_exists(), Ok(false));
    let alvo = if c.to_ascii_lowercase().ends_with(".lnk") { crate::task::inicio::atalho(c) } else { None }.unwrap_or_else(|| c.into());
    match entender_falha(erro, &e.message(), c, &alvo, ha(c), ha(&alvo)) {
        Falha::Nada => {}
        Falha::NoView => crate::casa::abrir_no_view(&alvo),
        Falha::AbrirCom => abrir_com(&alvo),
        Falha::Dizer(t, outro) => {
            let nome = if e_endereco(c) { nome_de(c).unwrap_or_else(|| c.into()) } else { crate::obra::nome(c) };
            let mut b = vec![crate::aviso::fecha("OK")];
            if outro { b.push(crate::aviso::faz(tr("Abrir com…"), move || abrir_com(&alvo))); }
            crate::aviso::mostrar(&nao_abriu(&nome), &t, b);
        }
    }
}
pub fn lixeira_cheia() -> bool { unsafe { let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; SHQueryRecycleBinW(None, &mut i).is_ok() && i.i64NumItems > 0 } }
/// Quantas vezes o Windows avisou que a Lixeira mudou. Perguntar a ela custa milissegundos. Fica em 0 sem ninguem escutando.
pub static LIXEIRA_MUDOU: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Um aviso quando a Lixeira enche ou esvazia.
pub fn vigiar_lixeira(h: HWND, mensagem: u32) {
    unsafe {
        let mut p = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(LIXEIRA), None, &mut p, 0, None).is_err() { return; }
        LIXEIRA_MUDOU.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        SHChangeNotifyRegister(h, SHCNRF_ShellLevel | SHCNRF_NewDelivery, SHCNE_ALLEVENTS.0 as i32, mensagem, 1, &SHChangeNotifyEntry { pidl: p, fRecursive: true.into() });
        CoTaskMemFree(Some(p as *const _));
    }
    // Aqueles avisos vem do Explorer. No disco do Windows, direto da pasta; nos outros nao, para nao prender um disco de tirar.
    let disco = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    vigiar(h, mensagem, crate::bar::lixeira::cestos().iter().map(|c| c.display().to_string()).filter(|c| c.to_uppercase().starts_with(&disco.to_uppercase())).collect());
}

// ---- Icones e miniaturas, fora da tela ----

pub struct Pedido { pub janela: isize, pub chave: String, pub caminho: String, pub px: i32, pub miniatura: bool, pub nuvem: bool }
/// Os pontos ja multiplicados pela transparencia. Sem pontos: o Windows nao tem imagem.
pub struct Chegada { pub janela: isize, pub chave: String, pub w: u32, pub h: u32, pub pontos: Vec<u8>, pub retrato: bool }

/// O pedido mais novo sai primeiro. A resposta chega a janela `h` como um Box<Chegada>.
pub fn oficina(h: HWND, mensagem: u32) -> Sender<Pedido> {
    let (manda, recebe) = channel::<Pedido>();
    let h = h.0 as isize;
    em_outra_linha(move || trabalhar(recebe, h, mensagem));
    manda
}
fn trabalhar(recebe: Receiver<Pedido>, h: isize, mensagem: u32) {
    let mut fila = vec![];
    loop {
        if fila.is_empty() { match recebe.recv() { Ok(p) => fila.push(p), Err(_) => return } }
        fila.extend(recebe.try_iter());
        let Some(p) = fila.pop() else { continue };
        let retrato = if p.miniatura { pontos(&p.caminho, p.px, SIIGBF_THUMBNAILONLY | if p.nuvem { SIIGBF_INCACHEONLY } else { SIIGBF_RESIZETOFIT }) } else { None };
        let (r, sim) = match retrato { Some(r) => (Some(r), true), None => (pontos(&p.caminho, p.px, SIIGBF_ICONONLY), false) };
        let (w, h2, v) = r.unwrap_or_default();
        let c = Box::into_raw(Box::new(Chegada { janela: p.janela, chave: p.chave, w, h: h2, pontos: v, retrato: sim }));
        unsafe { if PostMessageW(Some(HWND(h as *mut _)), mensagem, WPARAM(0), LPARAM(c as isize)).is_err() { drop(Box::from_raw(c)); return; } }
    }
}
fn pontos(caminho: &str, px: i32, como: SIIGBF) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = item(caminho).ok()?.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, como).ok()?;
        let r = dos_pontos(b);
        let _ = DeleteObject(b.into());
        r
    }
}
unsafe fn dos_pontos(b: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut i = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as *mut _)) == 0 || i.bmWidth <= 0 { return None; }
        let (w, h) = (i.bmWidth, i.bmHeight.abs());
        let mut v = vec![0u8; (w * h * 4) as usize];
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = CreateCompatibleDC(None);
        GetDIBits(dc, b, 0, h as u32, Some(v.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        // Imagem antiga, sem transparencia anotada: e toda opaca.
        if v.chunks_exact(4).all(|p| p[3] == 0) { v.chunks_exact_mut(4).for_each(|p| p[3] = 255); }
        Some((w as u32, h as u32, v))
    }
}

/// A imagem que segue o mouse ao arrastar. `meio`: onde o mouse segura.
pub fn figura(d: &IDataObject, w: i32, h: i32, meio: POINT, pintar: impl FnOnce(HDC)) {
    unsafe {
        let Ok(a) = CoCreateInstance::<_, IDragSourceHelper>(&CLSID_DragDropHelper, None, CLSCTX_ALL) else { return };
        let dc = CreateCompatibleDC(None);
        if let Some((b, _)) = quadro(dc, w, h) {
            let antes = SelectObject(dc, b.into());
            pintar(dc);
            let _ = GdiFlush();
            SelectObject(dc, antes);
            // O Windows fica com o bitmap se der certo.
            if a.InitializeFromBitmap(&SHDRAGIMAGE { sizeDragImage: SIZE { cx: w, cy: h }, ptOffset: meio, hbmpDragImage: b, crColorKey: COLORREF(0xFFFFFFFF) }, d).is_err() { let _ = DeleteObject(b.into()); }
        }
        let _ = DeleteDC(dc);
    }
}

/// Avisa quando algo muda nas pastas. O numero de cada uma vai no wParam.
pub fn vigiar(h: HWND, mensagem: u32, pastas: Vec<String>) {
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::Threading::*;
    let h = h.0 as isize;
    std::thread::spawn(move || unsafe {
        let (mut quais, mut alcas) = (vec![], vec![]);
        for (i, p) in pastas.iter().enumerate() {
            if let Ok(a) = FindFirstChangeNotificationW(&HSTRING::from(p.as_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES) { alcas.push(a); quais.push(i); }
        }
        if alcas.is_empty() { return; }
        loop {
            let i = WaitForMultipleObjects(&alcas, false, INFINITE).0 as usize;
            if i >= alcas.len() || PostMessageW(Some(HWND(h as *mut _)), mensagem, WPARAM(quais[i]), LPARAM(0)).is_err() { return; }
            Sleep(120); // uma copia grande avisa sem parar
            if FindNextChangeNotification(alcas[i]).is_err() { return; }
        }
    });
}
pub fn abrir_com(caminho: &str) { crate::com_qual::perguntar(caminho); }
pub fn miniatura(caminho: &str, px: i32) -> Option<(u32, u32, Vec<u8>)> { pontos(caminho, px, SIIGBF_THUMBNAILONLY).or_else(|| pontos(caminho, px, SIIGBF_ICONONLY)) }
pub fn so_icone(caminho: &str, px: i32) -> Option<(u32, u32, Vec<u8>)> { pontos(caminho, px, SIIGBF_ICONONLY) }
/// A miniatura, se houver. `guardada`: so a que o Windows ja tem, para nao baixar da nuvem.
pub fn retrato(caminho: &str, px: i32, guardada: bool) -> Option<(u32, u32, Vec<u8>)> { pontos(caminho, px, SIIGBF_THUMBNAILONLY | if guardada { SIIGBF_INCACHEONLY } else { SIIGBF_RESIZETOFIT }) }
/// O icone de um tipo de arquivo que nao esta no disco: um exemplo vazio, com a mesma terminacao.
pub fn icone_do_tipo(ext: &str, px: i32) -> Option<(u32, u32, Vec<u8>)> {
    let p = std::env::temp_dir().join("MacFiles");
    let _ = std::fs::create_dir_all(&p);
    let c = p.join(if ext.is_empty() { "tipo".into() } else { format!("tipo.{ext}") });
    if !c.exists() { std::fs::write(&c, b"").ok()?; }
    pontos(&c.display().to_string(), px, SIIGBF_ICONONLY)
}
pub fn so_miniatura(caminho: &str, px: i32) -> Option<(u32, u32, Vec<u8>)> { pontos(caminho, px, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK) }
/// Para as fotos: a mesma imagem que a oficina entregaria, na hora.
pub fn na_hora(p: Pedido) -> Chegada {
    let m = if p.miniatura { pontos(&p.caminho, p.px, SIIGBF_THUMBNAILONLY) } else { None };
    let retrato = m.is_some();
    let (w, h, pontos) = m.or_else(|| pontos(&p.caminho, p.px, SIIGBF_ICONONLY)).unwrap_or_default();
    Chegada { janela: p.janela, chave: p.chave, w, h, pontos, retrato }
}

#[cfg(test)]
pub fn verbos(m: &IContextMenu) -> Vec<String> {
    unsafe {
        let p = CreatePopupMenu().unwrap();
        let _ = m.QueryContextMenu(p, 0, 1, 0x7FFF, CMF_NORMAL);
        let v = (0..GetMenuItemCount(Some(p))).filter_map(|i| { let n = GetMenuItemID(p, i); if n == 0 || n > 0x7FFF { return None; } let mut b = [0u16; 128]; m.GetCommandString(n as usize - 1, 4, None, windows::core::PSTR(b.as_mut_ptr() as *mut u8), 128).ok()?; Some(crate::ajustes::de_largo(&b)) }).collect();
        let _ = DestroyMenu(p);
        v
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn atalho_sem_arquivo_responde_logo() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let d = std::env::temp_dir().join(format!("macdesk-atalho-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (alvo, lnk) = (d.join("alvo.txt"), d.join("x.lnk").display().to_string());
        std::fs::write(&alvo, "x").unwrap();
        unsafe { let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap(); s.SetPath(&HSTRING::from(alvo.as_os_str())).unwrap(); s.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(lnk.as_str()), true).unwrap(); }
        assert!(!sem_destino(&lnk));
        std::fs::remove_file(&alvo).unwrap();
        let t = std::time::Instant::now();
        assert!(sem_destino(&lnk));
        let t = t.elapsed(); println!("sem destino em {t:?}"); assert!(t.as_millis() < 1500, "{t:?}");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn sem_o_sublinhado() { assert_eq!(sem_tecla("E&xtrair && abrir "), "Extrair & abrir"); }
    #[test] fn o_que_fazer_quando_nao_abre() {
        let f = |e, c: &str, ha| entender_falha(e, "%1 falhou.\r\n", c, c, ha, ha);
        let diz = |t: &str| Falha::Dizer(t.into(), false);
        assert_eq!(f(ERROR_FILE_NOT_FOUND, r"C:\a\foto.jpg", false), diz("O arquivo foi movido, renomeado ou apagado."));
        // Existe, mas o programa que a abria sumiu.
        for e in [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_NO_ASSOCIATION] { assert_eq!(f(e, r"C:\a\foto.JPG", true), Falha::NoView); assert_eq!(f(e, r"C:\a\x.zzqq", true), Falha::AbrirCom); }
        assert_eq!(f(ERROR_CANCELLED, r"C:\a\x.exe", true), Falha::Nada);
        for (ha_alvo, r) in [(true, Falha::Nada), (false, diz("O arquivo deste atalho foi movido, renomeado ou apagado."))] { assert_eq!(entender_falha(ERROR_CANCELLED, "", r"C:\a\x.lnk", r"C:\b\y.exe", true, ha_alvo), r); }
        assert_eq!(f(ERROR_ACCESS_DENIED, r"C:\a\foto.jpg", true), diz("Você não tem permissão para abrir este arquivo."));
        // Um programa nunca vai para o "Abrir com".
        assert_eq!(f(ERROR_FILE_NOT_FOUND, r"C:\a\x.exe", true), diz("“x.exe” falhou."));
        assert_eq!(f(ERROR_SHARING_VIOLATION, r"C:\a\x.pdf", true), Falha::Dizer("“x.pdf” falhou.".into(), true));
        assert_eq!(f(ERROR_NO_ASSOCIATION, "zoom:1", false), diz("Nenhum programa instalado abre este endereço."));
        assert_eq!(entender_falha(ERROR_FILE_NOT_FOUND, "", r"C:\a\x.lnk", r"C:\b\foto.jpg", true, false), diz("O arquivo deste atalho foi movido, renomeado ou apagado."));
        assert_eq!(entender_falha(ERROR_FILE_NOT_FOUND, "", r"C:\a\x.lnk", r"C:\b\foto.jpg", true, true), Falha::NoView);
    }
}
