//! O que ha na area de trabalho: os arquivos da pessoa, os de todos e os icones do sistema, como a Lixeira.
use crate::idioma::tr;
use crate::ajustes::{TESTE, largo, numero};
use crate::casco;
use std::cmp::Ordering;
use std::os::windows::fs::MetadataExt;
use std::sync::atomic::Ordering::SeqCst;
use std::time::SystemTime;
use windows::Win32::UI::Shell::StrCmpLogicalW;
use windows::core::PCWSTR;

pub const LIXEIRA: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
/// Os do sistema e se aparecem quando a pessoa nunca escolheu.
const SISTEMA: [(&str, bool); 5] = [("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", false), ("::{59031A47-3F72-44A7-89C5-5595FE6B30EE}", false), ("::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", false), ("::{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", false), (LIXEIRA, true)];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ordem { #[default] Nome, Tipo, Data, Tamanho }
impl Ordem { pub fn de(n: u8) -> Ordem { [Ordem::Nome, Ordem::Tipo, Ordem::Data, Ordem::Tamanho][n as usize % 4] } }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Tipo { Sistema, Programas, Imagens, Filmes, Musicas, Pdfs, Documentos, Planilhas, Apresentacoes, Compactados, Codigo, Outros, Pasta }
impl Tipo {
    pub fn nome(self) -> &'static str {
        match self { Tipo::Programas => tr("Programas"), Tipo::Imagens => tr("Imagens"), Tipo::Filmes => tr("Filmes"), Tipo::Musicas => tr("Músicas"), Tipo::Pdfs => tr("PDFs"), Tipo::Documentos => tr("Documentos"), Tipo::Planilhas => tr("Planilhas"), Tipo::Apresentacoes => tr("Apresentações"),
            Tipo::Compactados => tr("Compactados"), Tipo::Codigo => tr("Código"), Tipo::Outros => tr("Outros"), Tipo::Sistema | Tipo::Pasta => "" }
    }
    fn da(ext: &str) -> Tipo {
        match ext {
            "lnk" | "url" | "exe" | "msi" | "appref-ms" | "bat" | "cmd" => Tipo::Programas,
            "png" | "jpg" | "jpeg" | "jfif" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "heif" | "avif" | "svg" | "psd" | "ai" | "ico" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" => Tipo::Imagens,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "m4v" => Tipo::Filmes,
            "mp3" | "flac" | "m4a" | "wav" | "ogg" | "aac" => Tipo::Musicas,
            "pdf" => Tipo::Pdfs,
            "doc" | "docx" | "txt" | "md" | "rtf" | "odt" => Tipo::Documentos,
            "xls" | "xlsx" | "xlsm" | "csv" | "ods" => Tipo::Planilhas,
            "ppt" | "pptx" | "odp" => Tipo::Apresentacoes,
            "zip" | "rar" | "7z" | "gz" | "tar" | "iso" => Tipo::Compactados,
            "js" | "ts" | "py" | "rs" | "cs" | "html" | "css" | "json" | "xml" | "yml" | "yaml" | "sql" | "ps1" | "sh" => Tipo::Codigo,
            _ => Tipo::Outros,
        }
    }
}

pub struct Item { pub nome: String, pub inteiro: String, pub caminho: String, pub chave: String, pub ext: String, pub tipo: Tipo, pub tamanho: u64, pub quando: u64, pub oculto: bool, pub nuvem: bool, pub enfeitada: bool }
impl Item {
    pub fn sistema(&self) -> bool { self.tipo == Tipo::Sistema }
    /// Quem tem miniatura no lugar do icone.
    pub fn ilustrado(&self) -> bool { matches!(self.tipo, Tipo::Imagens | Tipo::Filmes | Tipo::Pdfs) || matches!(self.ext.as_str(), "docx" | "xlsx" | "pptx" | "mp3" | "flac" | "m4a" | "stl" | "3mf") }
}

/// As pastas que formam a area de trabalho: a da pessoa, onde tudo o que e novo entra, e a de todos.
pub fn ler(pastas: &[String]) -> Vec<Item> {
    let mut v = vec![];
    let ver_ocultos = numero(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden") == Some(1);
    for (id, padrao) in SISTEMA {
        let esconde = if TESTE.load(SeqCst) { None } else { numero(r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel", &id[2..]) };
        if esconde.map_or(!padrao, |e| e != 0) { continue; }
        let nome = casco::nome_de(id).unwrap_or_else(|| tr("Lixeira").into());
        v.push(Item { inteiro: nome.clone(), nome, caminho: id.into(), chave: id.to_lowercase(), ext: String::new(), tipo: Tipo::Sistema, tamanho: 0, quando: 0, oculto: false, nuvem: false, enfeitada: true });
    }
    for d in pastas.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten() {
        let Ok(m) = d.metadata() else { continue };
        let a = m.file_attributes();
        // Oculto e do sistema (desktop.ini) nunca interessa, como no Explorer.
        if a & 6 == 6 || (a & 2 != 0 && !ver_ocultos) { continue; }
        let caminho = d.path().display().to_string();
        let inteiro = d.file_name().to_string_lossy().into_owned();
        let pasta = a & 0x10 != 0;
        let ext = if pasta { String::new() } else { d.path().extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() };
        let nome = if matches!(ext.as_str(), "lnk" | "url") { inteiro[..inteiro.len() - 4].to_string() } else { inteiro.clone() };
        v.push(Item { nome, inteiro, chave: caminho.to_lowercase(), caminho, tipo: if pasta { Tipo::Pasta } else { Tipo::da(&ext) }, ext, tamanho: m.len(), quando: m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs()),
            oculto: a & 2 != 0, nuvem: a & 0x441000 != 0, enfeitada: pasta && a & 5 != 0 });
    }
    v
}

/// "foto 2" antes de "foto 10".
fn por_nome(a: &Item, b: &Item) -> Ordering { unsafe { StrCmpLogicalW(PCWSTR(largo(&a.nome).as_ptr()), PCWSTR(largo(&b.nome).as_ptr())) }.cmp(&0) }
/// Os do sistema primeiro. Data e tamanho comecam pelo maior.
pub fn ordenar(v: &mut [Item], por: Ordem) {
    v.sort_by(|a, b| (!a.sistema()).cmp(&!b.sistema()).then_with(|| match por { Ordem::Nome => (a.tipo != Tipo::Pasta).cmp(&(b.tipo != Tipo::Pasta)), Ordem::Tipo => a.tipo.cmp(&b.tipo).then_with(|| a.ext.cmp(&b.ext)), Ordem::Data => b.quando.cmp(&a.quando), Ordem::Tamanho => b.tamanho.cmp(&a.tamanho) }).then_with(|| por_nome(a, b)));
}

/// O que aparece: um item ou uma pilha deles.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Coisa { Item(usize), Pilha(Tipo) }
/// Pilhas por tipo, como no Mac: quem esta sozinho no tipo aparece como e, e as pastas ficam soltas no fim.
pub fn empilhar(v: &[Item], aberta: Option<Tipo>) -> Vec<Coisa> {
    let mut r: Vec<Coisa> = (0..v.len()).filter(|i| v[*i].sistema()).map(Coisa::Item).collect();
    let mut tipos: Vec<Tipo> = v.iter().map(|i| i.tipo).filter(|t| !matches!(t, Tipo::Sistema | Tipo::Pasta)).collect();
    tipos.sort();
    tipos.dedup();
    for t in tipos {
        let dentro: Vec<Coisa> = (0..v.len()).filter(|i| v[*i].tipo == t).map(Coisa::Item).collect();
        if dentro.len() == 1 { r.extend(dentro); continue; }
        r.push(Coisa::Pilha(t));
        if aberta == Some(t) { r.extend(dentro); }
    }
    r.extend((0..v.len()).filter(|i| v[*i].tipo == Tipo::Pasta).map(Coisa::Item));
    r
}

#[cfg(test)]
mod testes {
    use super::*;
    fn i(nome: &str, tipo: Tipo, quando: u64) -> Item { Item { nome: nome.into(), inteiro: nome.into(), caminho: nome.into(), chave: nome.into(), ext: String::new(), tipo, tamanho: quando, quando, oculto: false, nuvem: false, enfeitada: false } }
    #[test] fn em_ordem() {
        let mut v = vec![i("foto 10", Tipo::Imagens, 3), i("foto 2", Tipo::Imagens, 9), i("b", Tipo::Pasta, 1), i("Lixeira", Tipo::Sistema, 0)];
        let nomes = |v: &[Item]| v.iter().map(|i| i.nome.clone()).collect::<Vec<_>>();
        ordenar(&mut v, Ordem::Nome); assert_eq!(nomes(&v), ["Lixeira", "b", "foto 2", "foto 10"]);
        ordenar(&mut v, Ordem::Data); assert_eq!(nomes(&v), ["Lixeira", "foto 2", "foto 10", "b"]);
    }
    #[test] fn pilhas() {
        let v = vec![i("L", Tipo::Sistema, 0), i("p", Tipo::Pasta, 0), i("a", Tipo::Imagens, 0), i("b", Tipo::Imagens, 0), i("c", Tipo::Pdfs, 0)];
        use Coisa::*;
        assert_eq!(empilhar(&v, None), [Item(0), Pilha(Tipo::Imagens), Item(4), Item(1)]);
        assert_eq!(empilhar(&v, Some(Tipo::Imagens)), [Item(0), Pilha(Tipo::Imagens), Item(2), Item(3), Item(4), Item(1)]);
    }
}
