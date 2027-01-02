//! Copiar, mover, renomear e apagar pelo motor do Windows, sem nenhuma tela dele: aqui se decide o que perguntar, e quem mostra e o andamento.rs.
//! Duas regras: nada e trocado sem a pessoa ter dito, e o que ia para a Lixeira nunca e apagado de vez por falta de espaco nela.
use crate::idioma::{tr, trf};
use crate::casco::{self, item};
use crate::itens::LIXEIRA;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement};

#[derive(Clone, Debug, PartialEq)]
pub enum Obra { Copiar(String), Mover(String), Lixeira, Apagar, Renomear(String), Esvaziar, /** Coisas que ja estao na Lixeira, pelo nome antigo de cada uma. */ DeVez(Vec<String>), Desfazer(Feito) }
/// O que foi feito, para desfazer: cada um com o caminho de antes e o de depois.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Feito { pub como: Como, pub pares: Vec<(String, String)> }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Como { #[default] Copia, Mudanca, Lixeira, Nome }
impl Como { pub fn nome(self) -> &'static str { match self { Como::Copia => tr("copiar"), Como::Mudanca => tr("mover"), Como::Lixeira => tr("apagar"), Como::Nome => tr("renomear") } } }

#[derive(Clone, Debug, PartialEq)]
pub struct Falha { pub de: String, pub motivo: String, passo: Option<Passo> }
impl Falha {
    pub fn de_novo(&self) -> bool { self.passo.is_some() }
    pub fn de_mentira(v: &[(&str, &str)]) -> Vec<Falha> { v.iter().map(|f| Falha { de: f.0.into(), motivo: f.1.into(), passo: None }).collect() }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Pergunta {
    /// O que esta la, o que chega, se sao duas pastas, se da para trocar e se ha outros depois deste.
    Existe { la: String, chega: String, pastas: bool, troca: bool, outros: bool },
    ApagarDeVez { quais: Vec<String> },
    TirarDaLixeira { quais: Vec<String> },
    /// Grande demais, ou de um disco sem Lixeira.
    SemLixeira { qual: String },
    Falhas(Vec<Falha>),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Resposta { Cancelar, Sim, Trocar, Dois, Pular }
/// A resposta e se ela vale para os proximos.
pub type Dito = (Resposta, bool);

#[derive(Default)]
pub struct Vivo { pub nome: String, pub pontos: (u64, u64), pub bytes: (u64, u64), pub itens: (u64, u64), pub pausado: bool, pub cancelado: bool, pub desde: Option<Instant> }
pub type Elo = Arc<Mutex<Vivo>>;
fn cancelou(v: &Elo) -> bool { v.lock().unwrap().cancelado }

/// Uma copia ou mudanca ja decidida.
#[derive(Clone, Debug, PartialEq)]
struct Passo { de: String, pasta: String, nome: Option<String>, troca: bool }
impl Passo { fn alvo(&self) -> PathBuf { Path::new(&self.pasta).join(self.nome.clone().unwrap_or_else(|| nome(&self.de))) } }
pub fn nome(c: &str) -> String { Path::new(c).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| c.into()) }
fn chave(p: &Path) -> String { p.display().to_string().to_lowercase() }
/// Tambem ve atalhos quebrados e o que nao se pode ler.
fn existe(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok() }
fn e_pasta(p: &Path) -> bool { std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) }

/// "foto.jpg" vira "foto - Cópia.jpg", ou "foto (2).jpg", com o primeiro numero livre.
fn nome_livre(pasta: &str, n: &str, copia: bool, dir: bool, usados: &HashSet<String>) -> String {
    let (base, ext) = if dir { (n, "") } else { match n.rfind('.') { Some(i) if i > 0 => n.split_at(i), _ => (n, "") } };
    (1..).map(|i| match (copia, i) { (true, 1) => trf("{0} - Cópia{1}", &[base, ext]), (true, i) => trf("{0} - Cópia ({1}){2}", &[base, &i.to_string(), ext]), (false, i) => format!("{base} ({}){ext}", i + 1) })
        .find(|t| { let p = Path::new(pasta).join(t); !existe(&p) && !usados.contains(&chave(&p)) }).unwrap()
}

#[derive(Default)]
struct Plano { passos: Vec<Passo>, vazias: Vec<PathBuf>, falhas: Vec<Falha>, usados: HashSet<String>, arquivos: Option<Resposta>, pastas: Option<Resposta> }
/// Decide, um a um, para onde vai cada item. Falso: a pessoa desistiu, e nada foi feito ainda.
fn planejar(p: &mut Plano, caminhos: &[String], pasta: &str, mover: bool, perguntar: &mut dyn FnMut(Pergunta) -> Dito) -> bool {
    for (i, c) in caminhos.iter().enumerate() {
        let (de, n) = (Path::new(c), nome(c));
        let alvo = Path::new(pasta).join(&n);
        let dir = e_pasta(de);
        let passo = |nome: Option<String>, troca| Passo { de: c.clone(), pasta: pasta.into(), nome, troca };
        if chave(&alvo) == chave(de) {
            // No mesmo lugar: mover nao muda nada, e copiar faz uma copia.
            if !mover { let livre = nome_livre(pasta, &n, true, dir, &p.usados); p.usados.insert(chave(&Path::new(pasta).join(&livre))); p.passos.push(passo(Some(livre), false)); }
            continue;
        }
        if dir && Path::new(&pasta.to_lowercase()).starts_with(chave(de)) { p.falhas.push(Falha { de: c.clone(), motivo: tr("Uma pasta não cabe dentro dela mesma").into(), passo: None }); continue; }
        let mut dois = p.usados.contains(&chave(&alvo));
        if !dois && existe(&alvo) {
            let (la, chega) = (e_pasta(&alvo), dir);
            let troca = la == chega;
            // O icone da pasta: fica o de quem ja estava.
            if n.eq_ignore_ascii_case("desktop.ini") { continue; }
            let lembrada = if la && chega { p.pastas } else { p.arquivos }.filter(|r| troca || *r != Resposta::Trocar);
            let r = match lembrada { Some(r) => r, None => {
                let (r, todos) = perguntar(Pergunta::Existe { la: alvo.display().to_string(), chega: c.clone(), pastas: la && chega, troca, outros: i + 1 < caminhos.len() || (la && chega) });
                if todos { if la && chega { p.pastas = Some(r); } else { p.arquivos = Some(r); } }
                r
            } };
            match r {
                Resposta::Cancelar | Resposta::Sim => return false,
                Resposta::Pular => continue,
                Resposta::Dois => dois = true,
                Resposta::Trocar if la && chega => {
                    // Juntar: cada item de dentro passa pela mesma conversa.
                    let dentro: Vec<String> = match std::fs::read_dir(de) { Ok(l) => l.flatten().map(|a| a.path().display().to_string()).collect(), Err(_) => { p.falhas.push(Falha { de: c.clone(), motivo: tr("Sem permissão para ler a pasta").into(), passo: Some(passo(None, true)) }); continue; } };
                    if !planejar(p, &dentro, &alvo.display().to_string(), mover, perguntar) { return false; }
                    if mover { p.vazias.push(de.into()); }
                    continue;
                }
                Resposta::Trocar if troca => { p.usados.insert(chave(&alvo)); p.passos.push(passo(None, true)); continue; }
                Resposta::Trocar => dois = true,
            }
        }
        let novo = dois.then(|| nome_livre(pasta, &n, false, dir, &p.usados));
        let s = passo(novo, false);
        p.usados.insert(chave(&s.alvo()));
        p.passos.push(s);
    }
    true
}

// ---- Quem o Windows avisa enquanto trabalha ----

#[derive(Default)]
struct Nota { pares: Vec<(String, String)>, falhas: Vec<(String, Option<Passo>, HRESULT)>, sem_lixeira: Option<String> }
#[implement(IFileOperationProgressSink)]
struct Olheiro { v: Elo, n: Arc<Mutex<Nota>>, trocar: HashSet<String>, lixeira: bool }
fn caminho(i: &Ref<IShellItem>) -> String { i.as_ref().map(caminho_de).unwrap_or_default() }
fn caminho_de(i: &IShellItem) -> String { unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s }).unwrap_or_default() } }
fn texto(p: &PCWSTR) -> Option<String> { if p.is_null() { None } else { unsafe { p.to_string() }.ok().filter(|t| !t.is_empty()) } }
const PARAR: HRESULT = COPYENGINE_E_USER_CANCELLED;
impl Olheiro_Impl {
    fn antes(&self, i: &Ref<IShellItem>, pasta: Option<&Ref<IShellItem>>, novo: &PCWSTR) -> Result<()> {
        if cancelou(&self.v) { return Err(PARAR.into()); }
        let c = caminho(i);
        self.v.lock().unwrap().nome = nome(&c);
        // Apareceu depois da conversa: ninguem deixou trocar.
        if let Some(p) = pasta {
            let alvo = Path::new(&caminho(p)).join(texto(novo).unwrap_or_else(|| nome(&c)));
            if existe(&alvo) && !self.trocar.contains(&chave(&alvo)) && chave(&alvo) != c.to_lowercase() { self.n.lock().unwrap().falhas.push((c, None, HRESULT::from_win32(ERROR_ALREADY_EXISTS.0))); return Err(PARAR.into()); }
        }
        Ok(())
    }
    fn depois(&self, i: &Ref<IShellItem>, pasta: Option<&Ref<IShellItem>>, novo: &PCWSTR, hr: HRESULT, feito: &Ref<IShellItem>) {
        let c = caminho(i);
        let mut n = self.n.lock().unwrap();
        if hr.is_err() {
            if hr != PARAR && hr != E_ABORT { let passo = pasta.map(|p| Passo { de: c.clone(), pasta: caminho(p), nome: texto(novo), troca: false }); n.falhas.push((c, passo, hr)); }
            return;
        }
        let f = caminho(feito);
        n.pares.push((c, f));
    }
}
impl IFileOperationProgressSink_Impl for Olheiro_Impl {
    fn StartOperations(&self) -> Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
    fn PreRenameItem(&self, _: u32, i: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { self.antes(&i, None, &PCWSTR::null()) }
    fn PostRenameItem(&self, _: u32, i: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, f: Ref<IShellItem>) -> Result<()> { self.depois(&i, None, &PCWSTR::null(), hr, &f); Ok(()) }
    fn PreMoveItem(&self, _: u32, i: Ref<IShellItem>, p: Ref<IShellItem>, n: &PCWSTR) -> Result<()> { self.antes(&i, Some(&p), n) }
    fn PostMoveItem(&self, _: u32, i: Ref<IShellItem>, p: Ref<IShellItem>, n: &PCWSTR, hr: HRESULT, f: Ref<IShellItem>) -> Result<()> { self.depois(&i, Some(&p), n, hr, &f); Ok(()) }
    fn PreCopyItem(&self, _: u32, i: Ref<IShellItem>, p: Ref<IShellItem>, n: &PCWSTR) -> Result<()> { self.antes(&i, Some(&p), n) }
    fn PostCopyItem(&self, _: u32, i: Ref<IShellItem>, p: Ref<IShellItem>, n: &PCWSTR, hr: HRESULT, f: Ref<IShellItem>) -> Result<()> { self.depois(&i, Some(&p), n, hr, &f); Ok(()) }
    fn PreDeleteItem(&self, como: u32, i: Ref<IShellItem>) -> Result<()> {
        self.antes(&i, None, &PCWSTR::null())?;
        // Sem este sinal, o Windows apagaria de vez: para tudo, e a pessoa decide.
        if self.lixeira && como & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { self.n.lock().unwrap().sem_lixeira = Some(caminho(&i)); return Err(E_ABORT.into()); }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, i: Ref<IShellItem>, hr: HRESULT, f: Ref<IShellItem>) -> Result<()> { self.depois(&i, None, &PCWSTR::null(), hr, &f); Ok(()) }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
}
/// No lugar da janela de progresso do Windows: por aqui passam os numeros, a pausa e o cancelar.
#[implement(IOperationsProgressDialog)]
struct Medidor { v: Elo }
impl IOperationsProgressDialog_Impl for Medidor_Impl {
    fn StartProgressDialog(&self, _: HWND, _: u32) -> Result<()> { Ok(()) }
    fn StopProgressDialog(&self) -> Result<()> { Ok(()) }
    fn SetOperation(&self, _: SPACTION) -> Result<()> { Ok(()) }
    fn SetMode(&self, _: u32) -> Result<()> { Ok(()) }
    fn UpdateProgress(&self, p: u64, pt: u64, b: u64, bt: u64, i: u64, it: u64) -> Result<()> { let mut v = self.v.lock().unwrap(); (v.pontos, v.bytes, v.itens) = ((p, pt), (b, bt), (i, it)); if v.desde.is_none() && p > 0 { v.desde = Some(Instant::now()); } Ok(()) }
    fn UpdateLocations(&self, _: Ref<IShellItem>, _: Ref<IShellItem>, i: Ref<IShellItem>) -> Result<()> { if let Some(i) = i.as_ref() { let n = nome(&caminho_de(i)); if !n.is_empty() { self.v.lock().unwrap().nome = n; } } Ok(()) }
    fn ResetTimer(&self) -> Result<()> { Ok(()) }
    fn PauseTimer(&self) -> Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> Result<()> { Ok(()) }
    fn GetMilliseconds(&self, a: *mut u64, b: *mut u64) -> Result<()> { unsafe { if !a.is_null() { *a = 0; } if !b.is_null() { *b = 0; } } Ok(()) }
    fn GetOperationStatus(&self) -> Result<PDOPSTATUS> {
        // Dizer PDOPS_PAUSED encerra com erro: a pausa e segurar a resposta.
        loop {
            { let v = self.v.lock().unwrap(); if v.cancelado { return Ok(PDOPS_CANCELLED); } if !v.pausado { return Ok(PDOPS_RUNNING); } }
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
}

enum Modo { Copiar, Mover, Lixeira, Apagar, Nome }
fn motor(modo: Modo, passos: &[Passo], v: &Elo) -> Nota {
    let n = Arc::new(Mutex::new(Nota::default()));
    let trocar = passos.iter().filter(|p| p.troca).map(|p| chave(&p.alvo())).collect();
    let r = (|| -> Result<()> { unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // Nenhuma tela do Windows, menos a de administrador, que so ele pode abrir.
        let f = FOF_NOCONFIRMATION | FOF_NOCONFIRMMKDIR | FOF_NOERRORUI | FOFX_SHOWELEVATIONPROMPT;
        op.SetOperationFlags(match modo { Modo::Apagar => f, Modo::Lixeira => f | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING, _ => f | FOF_ALLOWUNDO })?;
        op.SetProgressDialog(&IOperationsProgressDialog::from(Medidor { v: v.clone() }))?;
        let olheiro: IFileOperationProgressSink = Olheiro { v: v.clone(), n: n.clone(), trocar, lixeira: matches!(modo, Modo::Lixeira) }.into();
        let ficha = op.Advise(&olheiro)?;
        let mut ha = false;
        for p in passos {
            let i = match item(&p.de) { Ok(i) => i, Err(e) => { n.lock().unwrap().falhas.push((p.de.clone(), Some(p.clone()), e.code())); continue; } };
            let novo = p.nome.as_ref().map(HSTRING::from);
            let novo = novo.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
            match modo {
                Modo::Copiar => op.CopyItem(&i, &item(&p.pasta)?, novo, None)?,
                Modo::Mover => op.MoveItem(&i, &item(&p.pasta)?, novo, None)?,
                Modo::Nome => op.RenameItem(&i, novo, None)?,
                _ => op.DeleteItem(&i, None)?,
            }
            ha = true;
        }
        let r = if ha { op.PerformOperations() } else { Ok(()) };
        let _ = op.Unadvise(ficha);
        r
    } })();
    let mut n = std::mem::take(&mut *n.lock().unwrap());
    // Um erro que nao chegou por nenhum item: a pasta de destino sumiu, por exemplo.
    if let Err(e) = r { if n.falhas.is_empty() && n.sem_lixeira.is_none() && !cancelou(v) && e.code() != PARAR && e.code() != E_ABORT { if let Some(p) = passos.first() { n.falhas.push((p.de.clone(), Some(p.clone()), e.code())); } } }
    n
}
fn motivo(hr: HRESULT) -> String {
    match hr {
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => tr("Está aberto em outro programa").into(),
        h if h == HRESULT::from_win32(ERROR_SHARING_VIOLATION.0) => tr("Está aberto em outro programa").into(),
        COPYENGINE_E_ACCESS_DENIED_SRC | COPYENGINE_E_ACCESS_DENIED_DEST | COPYENGINE_E_ACCESSDENIED_READONLY | E_ACCESSDENIED => tr("Sem permissão").into(),
        COPYENGINE_E_DISK_FULL | COPYENGINE_E_DISK_FULL_CLEAN => tr("Não há espaço no disco").into(),
        COPYENGINE_E_PATH_NOT_FOUND_SRC | COPYENGINE_E_PATH_NOT_FOUND_DEST => tr("Não existe mais").into(),
        h if h == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) || h == HRESULT::from_win32(ERROR_PATH_NOT_FOUND.0) => tr("Não existe mais").into(),
        COPYENGINE_E_PATH_TOO_DEEP_SRC | COPYENGINE_E_PATH_TOO_DEEP_DEST => tr("O caminho é comprido demais").into(),
        h if h == HRESULT::from_win32(ERROR_ALREADY_EXISTS.0) => tr("Já existe um com esse nome").into(),
        h => { let t = h.message(); let t = t.trim().trim_end_matches('.'); if t.is_empty() { trf("Erro {0}", &[&format!("0x{:08X}", h.0)]) } else { t.into() } }
    }
}
/// Quando o de dentro falha, a pasta de fora falha junto: basta contar o de dentro.
fn falhas_de(n: &Nota) -> Vec<Falha> {
    let mut v: Vec<Falha> = vec![];
    for (c, passo, hr) in &n.falhas {
        if v.iter().any(|f| f.de == *c) || n.falhas.iter().any(|o| o.0 != *c && Path::new(&o.0).starts_with(c)) { continue; }
        v.push(Falha { de: c.clone(), motivo: motivo(*hr), passo: passo.clone() });
    }
    v
}
/// So os pedidos, e nao tudo o que havia dentro das pastas.
fn pares_de(n: &Nota, passos: &[Passo]) -> Vec<(String, String)> { n.pares.iter().filter(|p| !p.1.is_empty() && passos.iter().any(|s| s.de.eq_ignore_ascii_case(&p.0) && !s.troca)).cloned().collect() }

/// Faz tudo, conversando por `perguntar`. Devolve o que da para desfazer.
pub fn executar(obra: Obra, caminhos: Vec<String>, v: &Elo, perguntar: &mut dyn FnMut(Pergunta) -> Dito) -> Option<Feito> {
    let soltos = |c: &[String]| -> Vec<Passo> { c.iter().map(|c| Passo { de: c.clone(), pasta: String::new(), nome: None, troca: false }).collect() };
    let mut feito = Feito::default();
    match obra {
        Obra::Copiar(ref pasta) | Obra::Mover(ref pasta) => {
            let mover = matches!(obra, Obra::Mover(_));
            feito.como = if mover { Como::Mudanca } else { Como::Copia };
            let mut p = Plano::default();
            if !planejar(&mut p, &caminhos, pasta, mover, perguntar) { return None; }
            let mut falhas = p.falhas;
            loop {
                if !p.passos.is_empty() { let n = motor(if mover { Modo::Mover } else { Modo::Copiar }, &p.passos, v); feito.pares.extend(pares_de(&n, &p.passos)); let trocas: HashSet<String> = p.passos.iter().filter(|s| s.troca).map(|s| chave(&s.alvo())).collect(); falhas.extend(falhas_de(&n).into_iter().map(|mut f| { if let Some(s) = &mut f.passo { s.troca = trocas.contains(&chave(&s.alvo())); } f })); }
                if falhas.is_empty() || cancelou(v) { break; }
                if perguntar(Pergunta::Falhas(falhas.clone())).0 != Resposta::Sim { break; }
                // Uma copia que parou no meio pode ter deixado um pedaco: a pasta ja existir nao e motivo para falhar de novo.
                p.passos = falhas.iter().filter_map(|f| f.passo.clone()).collect();
                falhas = falhas.into_iter().filter(|f| f.passo.is_none()).collect();
                if p.passos.is_empty() { break; }
            }
            // As pastas que se juntaram a outras: so somem se ficaram vazias.
            for d in &p.vazias { let _ = std::fs::remove_dir(d); }
        }
        Obra::Lixeira => {
            feito.como = Como::Lixeira;
            let mut faltam = caminhos;
            loop {
                let passos = soltos(&faltam);
                let n = motor(Modo::Lixeira, &passos, v);
                feito.pares.extend(pares_de(&n, &passos));
                if cancelou(v) { break; }
                if let Some(q) = n.sem_lixeira.clone() {
                    let r = perguntar(Pergunta::SemLixeira { qual: q.clone() }).0;
                    if r == Resposta::Cancelar { break; }
                    if r == Resposta::Sim { let f = falhas_de(&motor(Modo::Apagar, &soltos(&[q.clone()]), v)); if !f.is_empty() { perguntar(Pergunta::Falhas(f)); } }
                    faltam.retain(|c| !c.eq_ignore_ascii_case(&q) && existe(Path::new(c)));
                    if faltam.is_empty() { break; }
                    continue;
                }
                let f = falhas_de(&n);
                if f.is_empty() || perguntar(Pergunta::Falhas(f)).0 != Resposta::Sim { break; }
                faltam.retain(|c| existe(Path::new(c)));
                if faltam.is_empty() { break; }
            }
        }
        Obra::Apagar => {
            if perguntar(Pergunta::ApagarDeVez { quais: caminhos.clone() }).0 != Resposta::Sim { return None; }
            let mut faltam = caminhos;
            loop {
                let f = falhas_de(&motor(Modo::Apagar, &soltos(&faltam), v));
                if f.is_empty() || cancelou(v) || perguntar(Pergunta::Falhas(f)).0 != Resposta::Sim { break; }
                faltam.retain(|c| existe(Path::new(c)));
                if faltam.is_empty() { break; }
            }
            return None;
        }
        Obra::Renomear(novo) => {
            feito.como = Como::Nome;
            let c = caminhos.first()?;
            let alvo = Path::new(c).parent()?.join(&novo);
            // Mudar so as maiusculas e o mesmo arquivo.
            if existe(&alvo) && chave(&alvo) != c.to_lowercase() { perguntar(Pergunta::Falhas(vec![Falha { de: c.clone(), motivo: trf("Já existe {0} aqui", &[&trf("“{0}”", &[&novo])]), passo: None }])); return None; }
            let passos = [Passo { de: c.clone(), pasta: String::new(), nome: Some(novo), troca: false }];
            loop {
                let n = motor(Modo::Nome, &passos, v);
                let f = falhas_de(&n);
                if f.is_empty() { feito.pares = pares_de(&n, &passos); break; }
                if perguntar(Pergunta::Falhas(f)).0 != Resposta::Sim { break; }
            }
        }
        Obra::Esvaziar => { if perguntar(Pergunta::ApagarDeVez { quais: vec![LIXEIRA.into()] }).0 == Resposta::Sim && !crate::ajustes::TESTE.load(std::sync::atomic::Ordering::SeqCst) { let _ = unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI) }; } return None; }
        Obra::DeVez(nomes) => {
            if perguntar(Pergunta::TirarDaLixeira { quais: nomes.clone() }).0 != Resposta::Sim { return None; }
            let mut faltam: Vec<(String, String)> = caminhos.into_iter().zip(nomes).collect();
            loop {
                let mut f = vec![];
                faltam.retain(|(c, n)| { if cancelou(v) { return false; } v.lock().unwrap().nome = n.clone(); match crate::bar::lixeira::apagar_de_vez(c) { Ok(()) => false, Err(motivo) => { f.push(Falha { de: n.clone(), motivo, passo: None }); true } } });
                if f.is_empty() || perguntar(Pergunta::Falhas(f)).0 != Resposta::Sim { break; }
            }
            return None;
        }
        Obra::Desfazer(f) => {
            let falhas = desfazer(&f, v);
            if !falhas.is_empty() { perguntar(Pergunta::Falhas(falhas)); }
            return None;
        }
    }
    (!feito.pares.is_empty()).then_some(feito)
}
fn desfazer(f: &Feito, v: &Elo) -> Vec<Falha> {
    let volta = || -> Vec<Passo> { f.pares.iter().filter_map(|(antes, depois)| { let p = Path::new(antes); Some(Passo { de: depois.clone(), pasta: p.parent()?.display().to_string(), nome: Some(nome(antes)), troca: false }) }).collect() };
    // Os que nao cabem de volta sao separados antes: um so nao pode parar os outros.
    let livres = |v: Vec<Passo>| -> (Vec<Passo>, Vec<Falha>) { let (a, b): (Vec<_>, Vec<_>) = v.into_iter().partition(|p| !existe(&p.alvo()) || chave(&p.alvo()) == p.de.to_lowercase()); (a, b.into_iter().map(|p| Falha { de: p.alvo().display().to_string(), motivo: tr("Já existe outro com esse nome").into(), passo: None }).collect()) };
    let mut r = vec![];
    match f.como {
        Como::Copia => { let p: Vec<Passo> = f.pares.iter().filter(|p| existe(Path::new(&p.1))).map(|p| Passo { de: p.1.clone(), pasta: String::new(), nome: None, troca: false }).collect(); let n = motor(Modo::Lixeira, &p, v); if let Some(q) = &n.sem_lixeira { r.push(Falha { de: q.clone(), motivo: tr("Não cabe na Lixeira").into(), passo: None }); } r.extend(falhas_de(&n)); }
        Como::Mudanca => { let (p, mut b) = livres(volta()); r.append(&mut b); r.extend(falhas_de(&motor(Modo::Mover, &p, v))); }
        Como::Nome => { let (p, mut b) = livres(volta()); r.append(&mut b); r.extend(falhas_de(&motor(Modo::Nome, &p, v))); }
        Como::Lixeira => { let (p, mut b) = livres(volta()); r.append(&mut b); r.extend(restaurar(&p)); }
    }
    r.iter_mut().for_each(|f| f.passo = None);
    r
}
/// Atende as mensagens enquanto isso: a Lixeira trabalha nesta mesma linha.
fn esperar(p: &Path) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let t = Instant::now();
    while !existe(p) {
        if t.elapsed().as_secs() >= 10 { return false; }
        let mut m = MSG::default();
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    true
}
/// Pela propria Lixeira, para ela esquecer do item junto.
fn restaurar(passos: &[Passo]) -> Vec<Falha> {
    let mut falta: Vec<&Passo> = passos.iter().collect();
    let _ = (|| -> Result<()> { unsafe {
        let e: IEnumShellItems = item(LIXEIRA)?.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let (mut v, mut n) = ([None], 0);
            if e.Next(&mut v, Some(&mut n)).is_err() || n == 0 || falta.is_empty() { break; }
            let Some(i) = v[0].take() else { break };
            let c = caminho_de(&i);
            if let Some(k) = falta.iter().position(|p| p.de.eq_ignore_ascii_case(&c)) {
                let m: IContextMenu = i.BindToHandler(None, &BHID_SFUIObject)?;
                if casco::ja(&m, "undelete").is_ok() && esperar(&falta[k].alvo()) { falta.remove(k); }
            }
        }
        Ok(())
    } })();
    falta.iter().map(|p| Falha { de: p.alvo().display().to_string(), motivo: tr("Não está mais na Lixeira").into(), passo: None }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    fn le(p: PathBuf) -> String { std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p:?}: {e}")) }
    fn t(p: &Path) -> String { p.display().to_string() }
    struct Base(PathBuf);
    impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn base(n: &str) -> Base { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let p = std::env::temp_dir().join(format!("MacDesk-obra-{n}-{}", std::process::id())); std::fs::create_dir_all(p.join("a")).unwrap(); std::fs::create_dir_all(p.join("b")).unwrap(); Base(p) }
    /// Responde na ordem e guarda o que foi perguntado.
    fn faz(o: Obra, c: &[PathBuf], r: &[Dito]) -> (Option<Feito>, Vec<Pergunta>) {
        let (mut q, mut r) = (vec![], r.iter());
        let f = executar(o, c.iter().map(|c| t(c)).collect(), &Elo::default(), &mut |p| { q.push(p.clone()); *r.next().unwrap_or_else(|| panic!("pergunta a mais: {p:?}")) });
        (f, q)
    }
    #[test] fn copiar_com_conflito() {
        let b = base("copiar"); let (a, d) = (b.0.join("a"), b.0.join("b"));
        for n in ["1.txt", "2.txt", "3.txt", "4.txt"] { std::fs::write(a.join(n), format!("novo {n}")).unwrap(); }
        for n in ["1.txt", "2.txt", "3.txt"] { std::fs::write(d.join(n), "velho").unwrap(); }
        let c: Vec<PathBuf> = ["1.txt", "2.txt", "3.txt", "4.txt"].iter().map(|n| a.join(n)).collect();
        // Cancelar no meio da conversa nao mexe em nada.
        let (f, _) = faz(Obra::Copiar(t(&d)), &c, &[(Resposta::Trocar, false), (Resposta::Cancelar, false)]);
        assert!(f.is_none() && le(d.join("1.txt")) == "velho" && !d.join("4.txt").exists());
        let (f, q) = faz(Obra::Copiar(t(&d)), &c, &[(Resposta::Trocar, false), (Resposta::Dois, false), (Resposta::Pular, false)]);
        assert_eq!(q.len(), 3);
        assert_eq!([le(d.join("1.txt")), le(d.join("2.txt")), le(d.join("2 (2).txt")), le(d.join("3.txt")), le(d.join("4.txt"))], ["novo 1.txt", "velho", "novo 2.txt", "velho", "novo 4.txt"]);
        // Desfazer leva as copias para a Lixeira e deixa o que foi trocado.
        let f = f.unwrap();
        assert_eq!(f.pares.len(), 2, "{f:?}");
        // No mesmo lugar: uma copia, sem perguntar.
        faz(Obra::Copiar(t(&a)), &c[..1], &[]); faz(Obra::Copiar(t(&a)), &c[..1], &[]);
        assert!(a.join("1 - Cópia.txt").exists() && a.join("1 - Cópia (2).txt").exists());
        // Dois com o mesmo nome, de pastas diferentes.
        let e = b.0.join("e"); std::fs::create_dir(&e).unwrap();
        faz(Obra::Copiar(t(&e)), &[a.join("1.txt"), d.join("1.txt")], &[]);
        assert!(e.join("1.txt").exists() && e.join("1 (2).txt").exists());
    }
    #[test] fn mover_juntando_pastas() {
        let b = base("mover"); let (a, d) = (b.0.join("a"), b.0.join("b"));
        for (p, x) in [(a.join("P/s"), "x"), (d.join("P/s"), "y")] { std::fs::create_dir_all(&p).unwrap(); std::fs::write(p.join("igual.txt"), x).unwrap(); std::fs::write(p.join(format!("so {x}.txt")), x).unwrap(); }
        std::fs::write(a.join("P/solto.txt"), "x").unwrap();
        // Para dentro dela mesma nao da.
        let (_, q) = faz(Obra::Mover(t(&a.join("P/s"))), &[a.join("P")], &[(Resposta::Cancelar, false)]);
        assert!(matches!(&q[..], [Pergunta::Falhas(f)] if f.len() == 1) && a.join("P/s").exists());
        // Juntar vale para as pastas de dentro; o arquivo repetido ainda pergunta.
        let (_, q) = faz(Obra::Mover(t(&d)), &[a.join("P")], &[(Resposta::Trocar, true), (Resposta::Dois, false)]);
        assert_eq!(q.len(), 2, "{q:?}");
        assert!(matches!(&q[1], Pergunta::Existe { pastas: false, .. }));
        assert_eq!([le(d.join("P/s/igual.txt")), le(d.join("P/s/igual (2).txt")), le(d.join("P/s/so x.txt")), le(d.join("P/s/so y.txt")), le(d.join("P/solto.txt"))], ["y", "x", "x", "y", "x"]);
        assert!(!a.join("P").exists());
        // Mover e desfazer.
        let (f, _) = faz(Obra::Mover(t(&a)), &[d.join("P")], &[]);
        assert!(a.join("P/solto.txt").exists() && !d.join("P").exists());
        faz(Obra::Desfazer(f.unwrap()), &[], &[]);
        assert!(!a.join("P").exists() && d.join("P/solto.txt").exists());
        // Renomear, e voltar.
        let (f, _) = faz(Obra::Renomear("Q".into()), &[d.join("P")], &[]);
        assert!(d.join("Q/solto.txt").exists());
        faz(Obra::Desfazer(f.unwrap()), &[], &[]);
        assert!(d.join("P/solto.txt").exists());
        std::fs::create_dir(d.join("R")).unwrap();
        let (f, q) = faz(Obra::Renomear("R".into()), &[d.join("P")], &[(Resposta::Cancelar, false)]);
        assert!(f.is_none() && q.len() == 1 && d.join("P").exists());
    }
    #[test] fn lixeira_ida_e_volta() {
        let b = base("lixo"); let a = b.0.join("a");
        std::fs::write(a.join("um.txt"), "1").unwrap(); std::fs::create_dir(a.join("P")).unwrap(); std::fs::write(a.join("P/dois.txt"), "2").unwrap();
        let (f, _) = faz(Obra::Lixeira, &[a.join("um.txt"), a.join("P")], &[]);
        let f = f.unwrap();
        assert!(!a.join("um.txt").exists() && !a.join("P").exists() && f.pares.len() == 2 && f.pares.iter().all(|p| p.1.to_lowercase().contains("$recycle.bin") && Path::new(&p.1).exists()), "{f:?}");
        faz(Obra::Desfazer(f), &[], &[]);
        assert_eq!([le(a.join("um.txt")), le(a.join("P/dois.txt"))], ["1", "2"]);
        // Aberto por outro: avisa, e tentar de novo funciona depois de fechar.
        use std::os::windows::fs::OpenOptionsExt;
        let preso = std::cell::RefCell::new(Some(std::fs::OpenOptions::new().read(true).share_mode(0).open(a.join("um.txt")).unwrap()));
        let mut n = 0;
        executar(Obra::Apagar, vec![t(&a.join("um.txt")), t(&a.join("P"))], &Elo::default(), &mut |p| { n += 1; match p { Pergunta::ApagarDeVez { quais } => { assert_eq!(quais.len(), 2); } Pergunta::Falhas(f) => { assert_eq!(f[0].motivo, "Está aberto em outro programa"); assert!(a.join("um.txt").exists() && !a.join("P").exists()); preso.borrow_mut().take(); } p => panic!("{p:?}") } (Resposta::Sim, false) });
        assert!(n == 2 && !a.join("um.txt").exists());
        // Dizer nao deixa tudo la.
        std::fs::write(a.join("fica.txt"), "1").unwrap();
        faz(Obra::Apagar, &[a.join("fica.txt")], &[(Resposta::Cancelar, false)]);
        assert!(a.join("fica.txt").exists());
    }
    #[test] fn pausar_e_cancelar() {
        let b = base("cancelar"); let (a, d) = (b.0.join("a"), b.0.join("b"));
        for n in 0..6 { std::fs::File::create(a.join(format!("{n}.bin"))).unwrap().set_len(150 << 20).unwrap(); }
        let v = Elo::default();
        let (x, c, para) = (v.clone(), (0..6).map(|n| t(&a.join(format!("{n}.bin")))).collect::<Vec<_>>(), t(&d));
        v.lock().unwrap().pausado = true;
        let l = std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } executar(Obra::Copiar(para), c, &x, &mut |p| panic!("{p:?}")) });
        std::thread::sleep(std::time::Duration::from_millis(900));
        assert!(!l.is_finished(), "a pausa nao segurou");
        { let mut v = v.lock().unwrap(); v.pausado = false; v.cancelado = true; }
        let f = l.join().unwrap();
        let prontos = std::fs::read_dir(&d).unwrap().flatten().filter(|a| a.metadata().unwrap().len() == 150 << 20).count();
        assert!(prontos < 6 && f.map_or(0, |f| f.pares.len()) <= prontos, "{prontos}");
        assert_eq!(std::fs::read_dir(&a).unwrap().count(), 6);
    }
}
