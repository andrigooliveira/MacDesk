//! O que cada escolha faz, e os menus. Roda sempre com o estado das janelas livre: um menu ou um dialogo pode mudar tudo no meio.
use crate::idioma::{tr, trf};
use super::escolher::Escolha;
use super::figuras::{self, Qual};
use super::janela::{self, Janela, Trabalho, com};
use super::lista::Modo;
use super::lugares::Lugar;
use super::pasta::{self, COMPUTADOR, Item, Junta, Por};
use super::{ajustes, apertar, espiar, icones, zip};
use crate::ajustes::largo;
use crate::andamento;
use crate::casco::{self, Nativo};
use crate::janela::{Fazer, bipe, copiar_texto, em_paginas, ler_de_fora, separar};
use crate::json::J;
use crate::menu::{self, limpar, pai, risco};
use crate::obra::Obra;
use crate::snap::imagem::Imagem;
use crate::snap::peca::{Jan, adiar, modal};
use crate::tela::*;
use std::io::Result as Io;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

#[derive(Clone, Debug)]
pub enum Acao {
    Nada, Item(Item), Abrir, NovaGuia(String), Reabrir, FecharGuia(u32), FecharOutras(u32), OutraGuia(bool), NovaJanela, Fechar, Buscar, EditarCaminho, Visitar(String), Voltar, Avancar, Subir, Lugar(String, bool),
    Espiar, AbrirCom, Mostrar(String), Fixar(Vec<String>), SubirFixado(String), DescerFixado(String), Copiar(bool), CopiarCaminho, Duplicar, Colar, Desfazer, Renomear, Apagar(bool), Propriedades, DaPasta, NovaPasta, Tudo,
    ExtrairAqui, ExtrairPara, /** Verdadeiro pergunta onde. */ ExtrairTudo(bool), Compactar, Vista(Modo), Icones(f32), Ordem(Por, bool), Junta(Junta), Ocultos, Atualizar, Terminal, DoWindows, Ajustes,
}
pub fn pedir(j: Jan, a: Acao) { adiar(move || fazer(j, a)); }

pub fn fazer(j: Jan, a: Acao) {
    let livre = |f: &mut dyn FnMut(&mut Janela)| { com(j, |n| { f(n); j.redesenhar(); }); };
    match a {
        Acao::Nada => {}
        Acao::Item(i) => abrir_item(j, i),
        Acao::Abrir => abrir_escolhidos(j),
        Acao::NovaGuia(c) => livre(&mut |n| n.abrir_guia(&c, None)),
        Acao::Reabrir => livre(&mut |n| if let Some(c) = n.fechadas.pop() { n.abrir_guia(&c, None); }),
        Acao::FecharGuia(id) => livre(&mut |n| n.fechar_guia(id)),
        Acao::FecharOutras(id) => livre(&mut |n| for g in n.guias.iter().map(|g| g.id).filter(|g| *g != id).collect::<Vec<_>>() { n.fechar_guia(g); }),
        Acao::OutraGuia(frente) => livre(&mut |n| { let t = n.guias.len(); n.mostrar_guia((n.atual + if frente { 1 } else { t - 1 }) % t); }),
        Acao::NovaJanela => if let Some(c) = com(j, |n| n.aqui().caminho.clone()) { if let Some(j) = janela::criar(&c, None, None, None) { janela::trazer(j); } },
        Acao::Fechar => unsafe { let _ = PostMessageW(Some(j.h()), WM_CLOSE, WPARAM(0), LPARAM(0)); },
        Acao::Buscar => livre(&mut |n| n.editar_busca()),
        Acao::EditarCaminho => livre(&mut |n| n.editar_caminho()),
        Acao::Visitar(t) => visitar(j, &t),
        Acao::Voltar => livre(&mut |n| { n.guia().voltar(); n.mudou(); }),
        Acao::Avancar => livre(&mut |n| { n.guia().avancar(); n.mudou(); }),
        Acao::Subir => livre(&mut |n| { n.guia().subir(); n.mudou(); }),
        Acao::Lugar(c, arquivo) => if !arquivo { livre(&mut |n| n.ir(&c, None)); } else if com(j, |n| n.escolha.is_some()) == Some(true) { fazer(j, Acao::Mostrar(c)); } else { casco::abrir(&c); },
        Acao::Espiar => espiar::alternar(j),
        Acao::AbrirCom => if let Some(i) = um(j) { if i.no_zip { abrir_de_dentro(j, i, true); } else { casco::abrir_com(&i.caminho); } },
        Acao::Mostrar(c) => if let Some(p) = pasta::acima(&c) { livre(&mut |n| n.ir(&p, Some(c.clone()))); },
        Acao::Fixar(v) => fixar(&v),
        Acao::SubirFixado(c) => mover_fixado(&c, -1),
        Acao::DescerFixado(c) => mover_fixado(&c, 1),
        Acao::Copiar(corta) => copiar(j, corta),
        Acao::CopiarCaminho => if let Some(v) = escolhidos(j) { unsafe { copiar_texto(j.h(), &v.join("\r\n")); } },
        Acao::Duplicar => if let (Some(v), Some(p)) = (escolhidos(j), onde_criar(j)) { unsafe { andamento::comecar(Obra::Copiar(p), v, false); } },
        Acao::Colar => colar(j),
        Acao::Desfazer => if !andamento::desfazer() { bipe(); },
        Acao::Renomear => livre(&mut |n| if n.aqui().de_verdade() { n.nomear(); }),
        Acao::Apagar(de_vez) => if let (Some(v), true) = (escolhidos(j), onde_criar(j).is_some()) { unsafe { andamento::comecar(if de_vez { Obra::Apagar } else { Obra::Lixeira }, v, false); } },
        Acao::Propriedades => if let Some(v) = escolhidos(j).filter(|_| com(j, |n| !n.aqui().no_zip) == Some(true)) { propriedades(v); },
        Acao::DaPasta => if let Some(c) = onde_criar(j) { propriedades(vec![c]); },
        Acao::NovaPasta => nova_pasta(j),
        Acao::Tudo => livre(&mut |n| { n.guia().lista.todos(true); n.mudou(); }),
        Acao::ExtrairAqui => if let Some(v) = escolhidos(j) { extrair_zips(j, v, None); },
        Acao::ExtrairPara => if let Some(v) = escolhidos(j) { let zip = com(j, |n| n.aqui().no_zip) == Some(true); escolher_pasta(j, move |p| if zip { tirar_para(j, v, p); } else { extrair_zips(j, v, Some(p)); }); },
        Acao::ExtrairTudo(pergunta) => { let Some((z, _)) = com(j, |n| zip::partir(&n.aqui().caminho)).flatten() else { return }; if pergunta { escolher_pasta(j, move |p| extrair_zips(j, vec![z], Some(p))); } else { extrair_zips(j, vec![z], None); } }
        Acao::Compactar => compactar(j),
        Acao::Vista(m) => janela::em_todas(|n| n.por_modo(m)),
        Acao::Icones(px) => janela::em_todas(|n| { n.por_modo(Modo::Icones); n.zoom(px, true); }),
        Acao::Ordem(p, desce) => { ajustes::por_ordem(p, desce); reordenar(); }
        Acao::Junta(q) => if let Some(c) = com(j, |n| n.aqui().caminho.clone()) { ajustes::por_junta(&c, q); reordenar(); },
        Acao::Ocultos => { ajustes::por("ShowHidden", J::Sim(!ajustes::sim("ShowHidden"))); reler_tudo(); }
        Acao::Atualizar => livre(&mut |n| n.guia().ler(true)),
        Acao::Terminal => if let Some(c) = onde_criar(j) { terminal(&c); },
        Acao::DoWindows => if let Some(c) = com(j, |n| n.aqui().caminho.clone()) { no_windows(&c); },
        Acao::Ajustes => super::opcoes::abrir(),
    }
}
pub fn reordenar() { super::guia::esquecer_vistas(); janela::em_todas(|n| { for g in &mut n.guias { g.reordenar(); } n.mudou(); }); }
pub fn reler_tudo() { super::guia::esquecer_vistas(); janela::em_todas(|n| { for g in &mut n.guias { g.ler(true); } }); }
fn escolhidos(j: Jan) -> Option<Vec<String>> { com(j, |n| n.escolhidos()).filter(|v| !v.is_empty()) }
fn um(j: Jan) -> Option<Item> { com(j, |n| n.aqui().lista.focado().cloned()).flatten() }
/// A pasta aberta, se der para criar e mudar arquivos nela.
fn onde_criar(j: Jan) -> Option<String> { com(j, |n| n.aqui().de_verdade().then(|| n.aqui().caminho.clone())).flatten() }
fn avisar(j: Jan, t: &str) { com(j, |n| n.avisar(t)); }

// ---- Abrir ----

fn abrir_item(j: Jan, i: Item) {
    if i.pasta { com(j, |n| n.ir(&i.caminho, None)); return; }
    if com(j, |n| n.escolha.is_some()) == Some(true) { super::escolher::aceitar(j); return; }
    if i.no_zip { return abrir_de_dentro(j, i, false); }
    super::lugares::usado(&i.caminho);
    if i.ext() == "zip" { com(j, |n| n.ir(&i.caminho, None)); } else { casco::abrir(&i.caminho); }
}
fn abrir_escolhidos(j: Jan) {
    let Some((v, escolha)) = com(j, |n| (n.aqui().lista.escolhidos().cloned().collect::<Vec<_>>(), n.escolha.is_some())) else { return };
    match v.len() { 0 => if escolha { super::escolher::aceitar(j); }, 1 => abrir_item(j, v.into_iter().next().unwrap()), _ if escolha => super::escolher::aceitar(j), _ => for i in v.into_iter().filter(|i| !i.pasta).take(15) { abrir_item(j, i); } }
}
/// Abre uma copia. So leitura, para ninguem editar achando que muda o zip.
fn abrir_de_dentro(j: Jan, i: Item, com_qual: bool) {
    let zip = i.ext() == "zip";
    tirar(j, vec![i.caminho], move |j, v| {
        let Some(c) = v.into_iter().next() else { return };
        if zip && !com_qual { com(j, |n| n.ir(&c, None)); return; }
        if let Ok(m) = std::fs::metadata(&c) { let mut p = m.permissions(); p.set_readonly(true); let _ = std::fs::set_permissions(&c, p); }
        if com_qual { casco::abrir_com(&c); } else { casco::abrir(&c); }
    });
}
fn visitar(j: Jan, t: &str) {
    let t = abrir_variaveis(t.trim().trim_matches('"'));
    let p = Path::new(&t);
    if t.is_empty() { return; }
    if p.is_dir() || zip::partir(&t).is_some() { com(j, |n| n.ir(&t, None)); }
    else if p.is_file() { fazer(j, Acao::Mostrar(super::guia::acertar(&t))); }
    else if t.contains("://") || t.starts_with("shell:") || t.starts_with("ms-") { casco::abrir(&t); }
    else { bipe(); avisar(j, tr("Não há nada nesse caminho.")); }
}
pub fn abrir_variaveis(t: &str) -> String { let (e, mut b) = (largo(t), vec![0u16; 32768]); let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(PCWSTR(e.as_ptr()), Some(&mut b)) }; if n == 0 { t.into() } else { crate::ajustes::de_largo(&b) } }
/// Um verbo do Windows neste caminho, fora da linha das janelas.
fn verbo(c: &str, v: &str, extra: &str) {
    let (nome, c, v, e) = (c.to_string(), largo(c), largo(v), largo(extra));
    casco::em_outra_linha(move || unsafe { let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: PCWSTR(v.as_ptr()), lpFile: PCWSTR(c.as_ptr()), lpParameters: PCWSTR(e.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() }; if let Err(e) = ShellExecuteExW(&mut i) { casco::avisar_falha(&nome, &e); } });
}
fn propriedades(v: Vec<String>) { if v.iter().any(|c| c.len() <= 3) { for c in v { verbo(&c, "properties", ""); } } else { unsafe { crate::info::abrir(v); } } }
/// "explore" nao passa por quem abre pastas: chega sempre ao Explorer do Windows.
fn no_windows(c: &str) { super::explorer::deixar_passar(); if c == COMPUTADOR { verbo("explorer.exe", "open", "shell:MyComputerFolder"); } else { verbo(c, "explore", ""); } }
fn terminal(c: &str) {
    if std::process::Command::new("wt.exe").args(["-d", c]).spawn().is_ok() { return; }
    use std::os::windows::process::CommandExt;
    // Uma janela propria: o programa nao tem console.
    let _ = std::process::Command::new("powershell.exe").current_dir(c).creation_flags(0x10).spawn();
}

// ---- Criar, copiar e colar ----

fn nova_pasta(j: Jan) {
    let Some(p) = onde_criar(j) else { bipe(); return };
    let c = livre_com_numero(&format!("{}\\{}", p.trim_end_matches('\\'), tr("Nova pasta")));
    match std::fs::create_dir(&c) { Ok(()) => { com(j, |n| { n.guia().escolher(&c, true); n.guia().ler(true); }); } Err(e) => { avisar(j, &pasta::motivo(&e)); } }
}
/// "Nova pasta", "Nova pasta 2", "Nova pasta 3"...
fn livre_com_numero(c: &str) -> String {
    let p = Path::new(c);
    let (base, ext) = match p.extension() { Some(e) => (c[..c.len() - e.len() - 1].to_string(), format!(".{}", e.to_string_lossy())), None => (c.to_string(), String::new()) };
    if !p.exists() { return c.into(); }
    (2..).map(|n| format!("{base} {n}{ext}")).find(|c| !Path::new(c).exists()).unwrap()
}
fn copiar(j: Jan, corta: bool) {
    let Some(v) = escolhidos(j) else { return };
    let Some(zip) = com(j, |n| n.aqui().no_zip) else { return };
    if zip { tirar(j, v, |_, v| { let _ = casco::copiar(&v, false); }); return; }
    if casco::copiar(&v, corta).is_err() { return; }
    janela::em_todas(|n| for g in &mut n.guias { g.lista.cortados = if corta { v.iter().cloned().collect() } else { Default::default() }; });
}
fn colar(j: Jan) {
    let Some(p) = onde_criar(j) else { bipe(); return };
    let base = p.trim_end_matches('\\');
    unsafe {
        let copiados = casco::copiados();
        if let Ok((d, corta)) = &copiados {
            if let Some(v) = casco::caminhos_de(d) { andamento::comecar(if *corta { Obra::Mover(p) } else { Obra::Copiar(p) }, v, *corta); if *corta { janela::em_todas(|n| for g in &mut n.guias { g.lista.cortados.clear(); }); } return; }
        }
        // Uma imagem ou um texto copiado vira arquivo.
        let feito = if let Some(b) = imagem_copiada() { let c = livre_com_numero(&format!("{base}\\{}.png", tr("Imagem colada"))); b.gravar(&c).map(|_| c) }
            else if let Some(t) = super::campo::ler_copiado() { let c = livre_com_numero(&format!("{base}\\{}.txt", tr("Texto colado"))); std::fs::write(&c, t).map(|_| c) }
            // O que nao tem lugar no disco, como um anexo de mensagem, passa pelo Windows.
            else if let Ok((d, corta)) = copiados { if casco::entregar(&d, &p, corta).is_err() { bipe(); } return; } else { bipe(); return };
        match feito { Ok(c) => { com(j, |n| { n.guia().escolher(&c, false); n.guia().ler(true); }); } Err(e) => avisar(j, &pasta::motivo(&e)) }
    }
}
fn imagem_copiada() -> Option<Imagem> {
    unsafe {
        let png = RegisterClipboardFormatW(w!("PNG"));
        let (qual, png) = if IsClipboardFormatAvailable(png).is_ok() { (png, true) } else if IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok() { (CF_DIB.0 as u32, false) } else { return None };
        OpenClipboard(None).ok()?;
        let b = GetClipboardData(qual).ok().and_then(|h| { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u8; if p.is_null() { return None; } let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec(); let _ = GlobalUnlock(g); Some(v) });
        let _ = CloseClipboard();
        let b = b?;
        let c = std::env::temp_dir().join(format!("macfiles-colada-{}.{}", std::process::id(), if png { "png" } else { "bmp" }));
        std::fs::write(&c, if png { b } else { com_cabeca(b)? }).ok()?;
        let i = Imagem::abrir(&c.display().to_string());
        let _ = std::fs::remove_file(c);
        i
    }
}
/// Um DIB com a cabeca que falta para ser um arquivo .bmp.
fn com_cabeca(b: Vec<u8>) -> Option<Vec<u8>> {
    let n = |i: usize| b.get(i..i + 4).map(|v| u32::from_le_bytes(v.try_into().unwrap()));
    let (tam, bits, modo, cores) = (n(0)?, u16::from_le_bytes(b.get(14..16)?.try_into().ok()?), n(16)?, n(32)?);
    let paleta = if cores > 0 { cores * 4 } else if bits <= 8 { 4 << bits } else { 0 } + if modo == 3 && tam == 40 { 12 } else { 0 };
    let mut v = b"BM".to_vec();
    v.extend((14 + b.len() as u32).to_le_bytes()); v.extend([0; 4]); v.extend((14 + tam + paleta).to_le_bytes()); v.extend(b);
    Some(v)
}

// ---- Fixados ----

pub fn por_fixados(v: Vec<String>) { ajustes::por_fixados(&v); ajustes::recolher("Fixados", false); }
fn mostrar_fixados() {
    let v = ajustes::fixados().unwrap_or_default();
    janela::em_todas(|n| {
        // Os que ja estavam nao sao lidos de novo: um disco de rede desligado prenderia a janela.
        let velhos = std::mem::take(&mut n.lado.fixados);
        n.lado.fixados = v.iter().map(|c| velhos.iter().find(|l| l.caminho.eq_ignore_ascii_case(c)).cloned().unwrap_or_else(|| super::lugares::da_pasta(c))).collect();
        n.andar();
    });
}
/// Fixa as que faltam ou, se ja estao todas, tira.
fn fixar(c: &[String]) {
    let mut v = ajustes::fixados().unwrap_or_default();
    if c.iter().all(|c| ajustes::fixado(c)) { v.retain(|p| !c.iter().any(|c| c.eq_ignore_ascii_case(p))); ajustes::por_fixados(&v); } else { v.extend(c.iter().filter(|c| !ajustes::fixado(c)).cloned()); por_fixados(v); }
    mostrar_fixados();
}
/// Fixa neste lugar. O que ja estava fixado so muda de posicao.
pub fn fixar_em(n: usize, c: Vec<String>) { por_fixados(encaixar(ajustes::fixados().unwrap_or_default(), n, c)); mostrar_fixados(); }
fn encaixar(mut v: Vec<String>, n: usize, c: Vec<String>) -> Vec<String> {
    let mut novas: Vec<String> = vec![];
    for c in c { let c = super::guia::acertar(&c); if !novas.iter().any(|x| x.eq_ignore_ascii_case(&c)) { novas.push(c); } }
    let vai = |p: &String| novas.iter().any(|c| c.eq_ignore_ascii_case(p));
    let n = n.min(v.len());
    let n = n - v[..n].iter().filter(|p| vai(p)).count();
    v.retain(|p| !vai(p));
    v.splice(n..n, novas.iter().cloned());
    v
}
fn mover_fixado(c: &str, passo: i32) { let mut v = ajustes::fixados().unwrap_or_default(); if let Some(i) = v.iter().position(|p| p.eq_ignore_ascii_case(c)) { let k = i as i32 + passo; if k >= 0 && (k as usize) < v.len() { v.swap(i, k as usize); ajustes::por_fixados(&v); mostrar_fixados(); } } }

// ---- Zips ----

/// Faz em outra linha, com a barra na janela. `fim` roda na linha das janelas, so se deu certo.
fn trabalhar<T: Send + 'static>(j: Jan, texto: String, f: impl FnOnce(&AtomicBool, &mut dyn FnMut(f64)) -> Io<T> + Send + 'static, fim: impl FnOnce(Jan, T) + Send + 'static) {
    let parar = Arc::new(AtomicBool::new(false));
    let p = parar.clone();
    // Um de cada vez em cada janela.
    if com(j, |n| { if n.trabalho.is_some() { return false; } n.trabalho = Some(Trabalho { texto, parte: 0.0, parar: p, desde: Instant::now() }); n.andar(); true }) != Some(true) { bipe(); return; }
    crate::casa::linha("files", move || {
        let mut disse = Instant::now();
        let r = f(&parar, &mut |v| if disse.elapsed().as_millis() > 40 { disse = Instant::now(); super::entregar(Box::new(move || { com(j, |n| if let Some(t) = &mut n.trabalho { t.parte = v as f32; }); j.redesenhar(); })); });
        super::entregar(Box::new(move || {
            com(j, |n| n.trabalho = None);
            j.redesenhar();
            match r { Ok(v) => fim(j, v), Err(_) if parar.load(SeqCst) => {} Err(e) => avisar(j, &falha(&e)) }
        }));
    });
}
fn falha(e: &std::io::Error) -> String { match e.kind() { std::io::ErrorKind::PermissionDenied => tr("O Windows não deixou gravar aqui.").into(), std::io::ErrorKind::StorageFull => tr("Não há espaço no disco.").into(), _ => e.to_string() } }
/// Extrai cada zip inteiro. Sem pasta escolhida, fica ao lado dele.
fn extrair_zips(j: Jan, v: Vec<String>, para: Option<String>) {
    let Some(z) = v.first().cloned() else { return };
    let (resto, um) = (v[1..].to_vec(), v.len() == 1);
    let Some(p) = para.clone().or_else(|| pasta::acima(&z)) else { return };
    let destino = p.clone();
    trabalhar(j, trf("Extraindo {0}…", &[&crate::obra::nome(&z)]), move |parar, andou| zip::extrair_tudo(&z, &p, parar, andou), move |j, c| {
        com(j, |n| if n.aqui().no_zip { if um { n.ir(&destino, Some(c)); } } else if super::guia::mesma(&n.aqui().caminho, &destino) { n.guia().escolher(&c, false); n.guia().ler(true); });
        if !resto.is_empty() { extrair_zips(j, resto, para); }
    });
}
fn passageira() -> std::path::PathBuf { std::env::temp_dir().join("MacFiles").join("zips") }
fn nova_passageira() -> Io<String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let p = passageira().join(format!("z-{:x}-{:x}-{}", pasta::agora(), std::process::id(), N.fetch_add(1, SeqCst)));
    std::fs::create_dir_all(&p)?;
    Ok(p.display().to_string())
}
/// Tira as copias de mais de dois dias, e so as pastas que nos criamos.
pub fn limpar_passageiros() {
    for p in std::fs::read_dir(passageira()).into_iter().flatten().flatten() {
        let velha = p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 172800));
        if velha && p.file_name().to_string_lossy().starts_with("z-") { soltar_leitura(&p.path()); let _ = std::fs::remove_dir_all(p.path()); }
    }
}
/// As copias abertas ficaram so para leitura, e assim o Windows nao as apaga.
#[allow(clippy::permissions_set_readonly_false)]
fn soltar_leitura(p: &Path) { for a in std::fs::read_dir(p).into_iter().flatten().flatten() { let Ok(m) = a.metadata() else { continue }; if m.is_dir() { soltar_leitura(&a.path()); } else if m.permissions().readonly() { let mut q = m.permissions(); q.set_readonly(false); let _ = std::fs::set_permissions(a.path(), q); } } }
pub fn puxar(v: &[String], parar: &AtomicBool, andou: &mut dyn FnMut(f64)) -> Io<Vec<String>> {
    let (z, _) = v.first().and_then(|c| zip::partir(c)).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
    zip::extrair(&z, &v.iter().map(|c| c[z.len() + 1..].to_string()).collect::<Vec<_>>(), &nova_passageira()?, parar, andou)
}
/// Tira estes itens do zip para uma pasta passageira.
pub fn tirar(j: Jan, v: Vec<String>, fim: impl FnOnce(Jan, Vec<String>) + Send + 'static) { trabalhar(j, tr("Extraindo…").into(), move |p, a| puxar(&v, p, a), fim); }
/// Extrai estes itens nesta pasta. Se ja houver um com o mesmo nome, a nossa janela pergunta.
pub fn tirar_para(j: Jan, v: Vec<String>, para: String) { tirar(j, v, move |_, v| unsafe { andamento::comecar(Obra::Mover(para), v, false); }); }
fn escolher_pasta(j: Jan, f: impl FnOnce(String) + 'static) {
    let Some(c) = com(j, |n| { let c = &n.aqui().caminho; zip::partir(c).and_then(|z| pasta::acima(&z.0)).unwrap_or(c.clone()) }) else { return };
    super::escolher::abrir(j, &c, Escolha::de_pasta(tr("Extrair para"), tr("Extrair aqui")), move |v| if let Some(c) = v.into_iter().next() { f(c); });
}
fn compactar(j: Jan) {
    let Some((v, p, t)) = com(j, |n| (n.aqui().lista.escolhidos().cloned().collect::<Vec<_>>(), n.aqui().caminho.clone(), n.aqui().titulo.clone())) else { return };
    if v.is_empty() || onde_criar(j).is_none() { return; }
    let nome = if let [i] = &v[..] { if i.pasta { i.nome.clone() } else { Path::new(&i.nome).file_stem().map_or(i.nome.clone(), |n| n.to_string_lossy().into()) } } else { t.replace(':', "") };
    let para = zip::vago(&format!("{}\\{nome}.zip", p.trim_end_matches('\\')));
    let c = para.clone();
    trabalhar(j, trf("Compactando {0}…", &[&format!("{nome}.zip")]), move |parar, andou| apertar::zipar(&v.iter().map(|i| i.caminho.clone()).collect::<Vec<_>>(), &para, parar, andou), move |j, _| { com(j, |n| { n.guia().escolher(&c, false); n.guia().ler(true); }); });
}

// ---- Arrastar para fora ----

thread_local! { /** O que esta sendo levado de dentro de um zip, enquanto o arrasto dura. */ static DO_ZIP: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) }; }
pub fn levando_do_zip() -> Vec<String> { DO_ZIP.with_borrow(|v| v.clone()) }
pub fn arrastar(j: Jan) {
    let Some((v, foco, zip, tam)) = com(j, |n| { let l = &n.aqui().lista; (l.escolhidos().cloned().collect::<Vec<_>>(), l.focado().cloned(), n.aqui().no_zip, l.icone.min(96.0)) }) else { return };
    if v.is_empty() { return; }
    let c: Vec<String> = v.iter().map(|i| i.caminho.clone()).collect();
    let arquivos = if zip {
        // Quem recebe espera os arquivos na hora: um pedaco muito grande prenderia a janela.
        if v.iter().map(|i| i.tamanho).sum::<u64>() > 512 << 20 { avisar(j, tr("É muita coisa para arrastar de dentro de um zip. Use Extrair para…")); return; }
        match puxar(&c, &AtomicBool::new(false), &mut |_| {}) { Ok(v) => v, Err(e) => { avisar(j, &falha(&e)); return; } }
    } else { c.clone() };
    let Ok(d) = casco::dados(&arquivos) else { return };
    let (k, s) = (j.k(), if tam < 48.0 { 48.0 } else { tam });
    let lado = ((s + 34.0) * k) as i32;
    casco::figura(&d, lado, lado, POINT { x: (s / 2.0 * k) as i32, y: ((s / 2.0 + 14.0) * k) as i32 }, |dc| {
        let Ok(t) = Tela::nova(true) else { return };
        let _ = t.pintar(dc, lado, lado, k, tinta(0), || {
            let mut q: Vec<&Item> = v.iter().collect();
            q.sort_by_key(|i| foco.as_ref() != Some(*i));
            for (p, i) in q.iter().take(3).enumerate().collect::<Vec<_>>().into_iter().rev() {
                let p = p as f32 * 5.0;
                let a = area(4.0 + p, 16.0 - p, s, s);
                match figuras::pegar(i, s, k) { Qual::Nosso(x) => t.colorido(x, a), Qual::Foto(_, f) => if let Some(b) = t.imagem(f.w, f.h, &f.pontos) { let z = (s / f.w as f32).min(s / f.h as f32); let (w, h) = (f.w as f32 * z, f.h as f32 * z); t.retrato(&b, area(a.x + (s - w) / 2.0, a.y + (s - h) / 2.0, w, h), if f.retrato { 5.0 } else { 0.0 }, 1.0); } }
            }
            if v.len() > 1 { let c = v.len().to_string(); let w = (t.medida(&c, 12.0, true) + 12.0).max(20.0); let a = area(s + 22.0 - w, 0.0, w, 20.0); t.cheio(a, 10.0, tinta(0xFFFF3B30)); t.texto(&c, a, 12.0, true, Lado::Meio, tinta(0xFFFFFFFF)); }
        });
    });
    DO_ZIP.set(if zip { c } else { vec![] });
    modal(|| unsafe { let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture(); let _ = SHDoDragDrop(Some(j.h()), &d, None, if zip { DROPEFFECT_COPY } else { DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK }); });
    DO_ZIP.set(vec![]);
    com(j, |n| { n.guia().lista.soltar(true, true); n.por_sob(super::janela::Sob::Nada); });
}

// ---- Menus ----

#[derive(Default)]
struct Montar { v: Vec<menu::Item>, a: Vec<Acao> }
impl Montar {
    fn fazer(&mut self, icone: &'static str, texto: &'static str, ponta: &'static str, marcado: bool, a: Acao) -> menu::Item { self.a.push(a); menu::Item { ponta: tr(ponta).into(), ..menu::item(icone, tr(texto), marcado, Fazer::Escolha(self.a.len() - 1)) } }
    fn mais(&mut self, icone: &'static str, texto: &'static str, ponta: &'static str, a: Acao) { let i = self.fazer(icone, texto, ponta, false, a); self.v.push(i); }
    fn se(&mut self, vale: bool, icone: &'static str, texto: &'static str, ponta: &'static str, a: Acao) { let mut i = self.fazer(icone, texto, ponta, false, a); i.inativo = !vale; self.v.push(i); }
    fn risco(&mut self) { self.v.push(risco()); }
    fn titulo(&mut self, t: &'static str) { let mut i = menu::item("", tr(t), false, Fazer::Nada); i.inativo = true; self.v.push(i); }
    fn grupo(&mut self, icone: &'static str, texto: &'static str, v: Vec<menu::Item>) { self.v.push(pai(icone, tr(texto), Rc::new(move || v.clone()))); }
    fn vistas(&mut self) -> Vec<menu::Item> {
        let (m, px) = (ajustes::modo(), ajustes::num("IconSize") as f32);
        const T: [(f32, &str); 4] = [(200.0, "Ícones extragrandes"), (128.0, "Ícones grandes"), (84.0, "Ícones médios"), (48.0, "Ícones pequenos")];
        let perto = T.iter().min_by(|a, b| (a.0 - px).abs().total_cmp(&(b.0 - px).abs())).unwrap().0;
        let mut v: Vec<_> = T.iter().map(|(t, n)| self.fazer(icones::VISTAS, n, "", m == Modo::Icones && perto == *t, Acao::Icones(*t))).collect();
        v.push(risco());
        v.extend([(Modo::Detalhes, "Detalhes", "Ctrl+2"), (Modo::Compacta, "Compacta", "Ctrl+3"), (Modo::Lado, "Lado a lado", "Ctrl+4"), (Modo::Conteudo, "Conteúdo", "Ctrl+5")].map(|(q, n, p)| self.fazer(icones::DOCUMENTO, n, p, m == q, Acao::Vista(q))));
        v
    }
    fn ordens(&mut self, discos: bool) -> Vec<menu::Item> {
        let (p, desce) = (ajustes::ordem(), ajustes::sim("Descending"));
        let mut v: Vec<_> = [(Por::Nome, "Nome", icones::TEXTO), (Por::Data, if discos { "Uso" } else { "Data" }, icones::RELOGIO), (Por::Tipo, if discos { "Disponível" } else { "Tipo" }, icones::CAMADAS), (Por::Tamanho, "Tamanho", icones::TAMANHO)].into_iter().map(|(q, n, i)| self.fazer(i, n, "", p == q, Acao::Ordem(q, matches!(q, Por::Data | Por::Tamanho)))).collect();
        v.push(risco());
        v.push(self.fazer(icones::SENTIDO, "Crescente", "", !desce, Acao::Ordem(p, false)));
        v.push(self.fazer(icones::SENTIDO, "Decrescente", "", desce, Acao::Ordem(p, true)));
        v
    }
    fn juntas(&mut self, c: &str) -> Vec<menu::Item> { let j = ajustes::junta_de(c); JUNTAS.iter().map(|(q, n, i)| self.fazer(i, n, "", j == *q, Acao::Junta(*q))).collect() }
    fn fixar(&mut self, v: Vec<String>) { let sim = v.iter().all(|c| ajustes::fixado(c)); self.mais(if sim { icones::SOLTAR } else { icones::FIXAR }, if sim { "Desafixar da barra lateral" } else { "Fixar na barra lateral" }, "", Acao::Fixar(v)); }
    fn escolher(self, j: Jan) { if let Fazer::Escolha(n) = modal(|| unsafe { menu::escolher(limpar(self.v)) }) { fazer(j, self.a[n].clone()); } }
}
pub const JUNTAS: [(Junta, &str, &str); 5] = [(Junta::Nada, "Nenhum", icones::DOCUMENTO), (Junta::Nome, "Nome", icones::TEXTO), (Junta::Data, "Data", icones::RELOGIO), (Junta::Tipo, "Tipo", icones::CAMADAS), (Junta::Tamanho, "Tamanho", icones::TAMANHO)];

pub fn menu_de_vista(j: Jan) { let mut m = Montar::default(); m.v = m.vistas(); m.escolher(j); }
pub fn menu_de_ordem(j: Jan) {
    let Some(c) = com(j, |n| n.aqui().caminho.clone()) else { return };
    let mut m = Montar::default();
    m.titulo("Ordenar por");
    let v = m.ordens(c == COMPUTADOR); m.v.extend(v);
    if c != COMPUTADOR { m.risco(); m.titulo("Agrupar esta pasta por"); let v = m.juntas(&c); m.v.extend(v); }
    m.escolher(j);
}
pub fn menu_da_guia(j: Jan, id: u32) {
    let Some((c, n)) = com(j, |n| (n.guias.iter().find(|g| g.id == id).map_or(COMPUTADOR.to_string(), |g| g.caminho.clone()), n.guias.len())) else { return };
    let mut m = Montar::default();
    m.mais(icones::GUIA_NOVA, "Nova guia", "Ctrl+T", Acao::NovaGuia(COMPUTADOR.into()));
    m.mais(icones::CAMADAS, "Duplicar guia", "", Acao::NovaGuia(c));
    m.risco();
    m.mais(icones::FECHAR, "Fechar guia", "Ctrl+W", Acao::FecharGuia(id));
    m.se(n > 1, icones::FECHAR, "Fechar as outras guias", "", Acao::FecharOutras(id));
    m.escolher(j);
}
pub fn menu_do_lugar(j: Jan, l: Lugar) {
    let anda = com(j, |n| n.escolha.is_none()) == Some(true);
    let mut m = Montar::default();
    m.mais(icones::ABRIR, "Abrir", "", Acao::Lugar(l.caminho.clone(), l.arquivo));
    if !l.arquivo && anda { m.mais(icones::GUIA_NOVA, "Abrir em nova guia", "", Acao::NovaGuia(l.caminho.clone())); }
    if l.arquivo { m.mais(icones::MOSTRAR, "Mostrar na pasta", "", Acao::Mostrar(l.caminho.clone())); }
    if !l.arquivo && l.caminho != COMPUTADOR { m.fixar(vec![l.caminho.clone()]); }
    let v = ajustes::fixados().unwrap_or_default();
    if let Some(i) = v.iter().position(|c| c.eq_ignore_ascii_case(&l.caminho)) { if i > 0 { m.mais("", "Mover para cima", "", Acao::SubirFixado(l.caminho.clone())); } if i + 1 < v.len() { m.mais("", "Mover para baixo", "", Acao::DescerFixado(l.caminho)); } }
    m.escolher(j);
}
/// As nossas opcoes e, no meio, todas as do Windows e dos outros programas.
pub fn menu_da_lista(j: Jan, item: bool) {
    // Os programas rodam codigo deles enquanto o menu e lido, e um segundo clique pode chegar no meio.
    static LENDO: AtomicBool = AtomicBool::new(false);
    if LENDO.swap(true, SeqCst) { return; }
    let Some((v, c, zip, busca, anda)) = com(j, |n| (n.aqui().lista.escolhidos().cloned().collect::<Vec<_>>(), n.aqui().caminho.clone(), n.aqui().no_zip, !n.aqui().busca.is_empty(), n.escolha.is_none())) else { LENDO.store(false, SeqCst); return };
    let caminhos: Vec<String> = v.iter().map(|i| i.caminho.clone()).collect();
    let n = if zip || !item && c == COMPUTADOR { None } else { modal(|| ler_de_fora(j.h(), if item { &caminhos } else { &[] }, &c)) };
    LENDO.store(false, SeqCst);
    let m = if item { let Some(f) = v.first() else { return }; let f = com(j, |n| n.aqui().lista.focado().cloned()).flatten().filter(|x| v.contains(x)).unwrap_or(f.clone()); do_item(&v, &f, &c, zip, busca, anda, n.as_ref()) } else { do_fundo(&c, zip, n.as_ref()) };
    let mut p = POINT::default();
    unsafe { let _ = GetCursorPos(&mut p); }
    let f = modal(|| unsafe { menu::escolher(limpar(m.v)) });
    match (f, n) {
        (Fazer::Escolha(k), _) => fazer(j, m.a[k].clone()),
        (Fazer::AbrirCom, _) => fazer(j, Acao::AbrirCom),
        (Fazer::DoPrograma(id), Some(n)) => modal(|| n.rodar(id, j.h(), p)),
        (Fazer::Criar(id), Some(n)) => {
            let ver = || std::fs::read_dir(&c).into_iter().flatten().flatten().map(|a| a.path()).collect::<std::collections::HashSet<_>>();
            let antes = ver();
            modal(|| n.rodar(id, j.h(), p));
            if let Some(a) = ver().into_iter().find(|a| !antes.contains(a)) { com(j, |n| { n.guia().escolher(&a.display().to_string(), true); n.guia().ler(true); }); }
        }
        _ => {}
    }
}
fn mais_opcoes(m: &mut Montar, v: Vec<menu::Item>) { let v = limpar(v); if !v.is_empty() { m.v.push(pai(icones::JANELA, tr("Mais opções"), Rc::new(move || em_paginas(v.clone(), 18)))); } }
fn do_item(v: &[Item], i: &Item, c: &str, no_zip: bool, busca: bool, anda: bool, n: Option<&Rc<Nativo>>) -> Montar {
    let (mut m, um, real) = (Montar::default(), v.len() == 1, c != COMPUTADOR && !no_zip);
    let f = n.map(separar).unwrap_or_default();
    m.mais(icones::ABRIR, "Abrir", "Enter", if um { Acao::Item(i.clone()) } else { Acao::Abrir });
    if i.pasta && anda && !no_zip { m.mais(icones::GUIA_NOVA, "Abrir em nova guia", "", Acao::NovaGuia(i.caminho.clone())); }
    if !i.pasta { m.mais(icones::OLHO, "Espiar", "Espaço", Acao::Espiar); }
    if !i.pasta && anda { match f.abrir_com { Some(a) => m.v.push(pai(icones::VISTAS, tr("Abrir com"), a)), None => m.mais(icones::VISTAS, "Abrir com…", "", Acao::AbrirCom) } }
    if busca { m.mais(icones::MOSTRAR, "Mostrar na pasta", "", Acao::Mostrar(i.caminho.clone())); }
    if !no_zip && v.iter().all(|i| i.pasta) { m.fixar(v.iter().map(|i| i.caminho.clone()).collect()); }
    m.risco();
    m.v.extend(f.vista);
    m.risco();
    m.se(real, icones::RECORTAR, "Recortar", "Ctrl+X", Acao::Copiar(true));
    m.mais(icones::COPIAR, "Copiar", "Ctrl+C", Acao::Copiar(false));
    m.mais(icones::TEXTO, "Copiar caminho", "Ctrl+Shift+C", Acao::CopiarCaminho);
    m.se(real, icones::CAMADAS, "Duplicar", "Ctrl+D", Acao::Duplicar);
    m.risco();
    if no_zip { m.mais(icones::EXTRAIR, "Extrair para…", "", Acao::ExtrairPara); } else if v.iter().all(|i| !i.pasta && i.ext() == "zip") { m.mais(icones::EXTRAIR, "Extrair aqui", "", Acao::ExtrairAqui); m.mais(icones::EXTRAIR, "Extrair para…", "", Acao::ExtrairPara); }
    m.se(real, icones::ZIPAR, "Compactar", "", Acao::Compactar);
    m.v.extend(f.atalho);
    m.v.extend(f.enviar.map(|a| pai(crate::janela::ENVIAR, tr("Enviar para"), a)));
    m.se(real && um, icones::LAPIS, "Renomear", "F2", Acao::Renomear);
    m.se(real, icones::LIXO, "Mover para a Lixeira", "Del", Acao::Apagar(false));
    m.risco();
    m.se(!no_zip, icones::INFO, "Propriedades", "Alt+Enter", Acao::Propriedades);
    mais_opcoes(&mut m, f.resto);
    m
}
fn do_fundo(c: &str, no_zip: bool, n: Option<&Rc<Nativo>>) -> Montar {
    let (mut m, disco, real) = (Montar::default(), c == COMPUTADOR, c != COMPUTADOR && !no_zip);
    let f = n.map(separar).unwrap_or_default();
    if no_zip { m.mais(icones::EXTRAIR, "Extrair tudo", "", Acao::ExtrairTudo(false)); m.mais(icones::EXTRAIR, "Extrair tudo para…", "", Acao::ExtrairTudo(true)); m.risco(); }
    m.se(real, icones::PASTA, "Nova pasta", "Ctrl+Shift+N", Acao::NovaPasta);
    m.v.extend(f.novo.filter(|_| real).map(|a| pai(icones::DOCUMENTO, tr("Novo arquivo"), a)));
    m.se(real, icones::COPIAR, "Colar", "Ctrl+V", Acao::Colar);
    if let Some(n) = andamento::a_desfazer() { let mut i = m.fazer(icones::DESFAZER, "", "Ctrl+Z", false, Acao::Desfazer); i.texto = trf("Desfazer {0}", &[tr(n)]); m.v.push(i); }
    m.risco();
    let v = m.vistas(); m.grupo(icones::VISTAS, "Ver como", v);
    let v = m.ordens(disco); m.grupo(icones::ORDEM, "Ordenar por", v);
    if !disco { let v = m.juntas(c); m.grupo(icones::CAMADAS, "Agrupar por", v); }
    m.mais(icones::OLHO, if ajustes::sim("ShowHidden") { "Esconder arquivos ocultos" } else { "Mostrar arquivos ocultos" }, "Ctrl+H", Acao::Ocultos);
    m.mais(icones::ATUALIZAR, "Atualizar§reler", "F5", Acao::Atualizar);
    m.risco();
    m.v.extend(f.vista);
    m.risco();
    if real { m.fixar(vec![c.into()]); }
    m.se(real, icones::TERMINAL, "Abrir no Terminal", "", Acao::Terminal);
    m.se(!no_zip, icones::JANELA, "Abrir no Explorer do Windows", "", Acao::DoWindows);
    m.risco();
    m.se(real, icones::INFO, "Propriedades", "", Acao::DaPasta);
    mais_opcoes(&mut m, f.resto);
    m
}

#[cfg(test)]
mod testes {
    use super::*;
    fn v(t: &[&str]) -> Vec<String> { t.iter().map(|t| t.to_string()).collect() }
    #[test] fn fixa_no_lugar_certo() {
        assert_eq!(encaixar(v(&["C:\\a", "C:\\b", "C:\\c"]), 3, v(&["C:\\A\\"])), v(&["C:\\b", "C:\\c", "C:\\A"]));
        assert_eq!(encaixar(v(&["C:\\a", "C:\\b"]), 1, v(&["C:\\n", "C:\\N", "C:\\b"])), v(&["C:\\a", "C:\\n", "C:\\b"]));
        assert_eq!(encaixar(vec![], 9, v(&["C:\\a"])), v(&["C:\\a"]));
    }
    #[test] fn nomes_livres() {
        let d = std::env::temp_dir().join(format!("macfiles-livre-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Nova pasta")).unwrap();
        let c = |n: &str| d.join(n).display().to_string();
        assert_eq!(livre_com_numero(&c("Nova pasta")), c("Nova pasta 2"));
        std::fs::write(d.join("Imagem colada.png"), "").unwrap();
        assert_eq!(livre_com_numero(&c("Imagem colada.png")), c("Imagem colada 2.png"));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn o_dib_vira_bmp() {
        let mut b = vec![0u8; 44];
        (b[0], b[4], b[8], b[12], b[14]) = (40, 1, 1, 1, 32);
        b[40..].copy_from_slice(&[10, 20, 30, 255]);
        let r = com_cabeca(b).unwrap();
        assert_eq!((&r[..2], u32::from_le_bytes(r[10..14].try_into().unwrap()), r.len()), (&b"BM"[..], 54, 58));
    }
    #[test] fn os_menus_tem_o_que_se_espera() {
        let i = Item { nome: "a.zip".into(), caminho: "C:\\x\\a.zip".into(), ..Default::default() };
        let tem = |m: &Montar, t: &str| m.v.iter().any(|i| i.texto == t && !i.inativo);
        let m = do_item(std::slice::from_ref(&i), &i, "C:\\x", false, false, true, None);
        assert!(tem(&m, "Extrair aqui") && tem(&m, "Renomear") && tem(&m, "Espiar") && !tem(&m, "Abrir em nova guia"));
        let dentro = Item { no_zip: true, nome: "b.txt".into(), caminho: "C:\\x\\a.zip\\b.txt".into(), ..Default::default() };
        let m = do_item(std::slice::from_ref(&dentro), &dentro, "C:\\x\\a.zip", true, false, true, None);
        assert!(tem(&m, "Extrair para…") && tem(&m, "Copiar") && !tem(&m, "Recortar") && !tem(&m, "Propriedades"));
        let m = do_fundo(COMPUTADOR, false, None);
        assert!(!tem(&m, "Nova pasta") && !tem(&m, "Agrupar por") && tem(&m, "Ver como"));
    }
}
