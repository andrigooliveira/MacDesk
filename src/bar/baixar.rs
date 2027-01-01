//! A colecao de icones publicada no GitHub, so quando a pessoa pede.
use super::ajustes;
use crate::files::zip;
use std::io::{Error, Result, Write};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

const ONDE: &str = "/andrigooliveira/MacBar/releases/download/icones/MacBar-icones.zip"; const MAXIMO: u64 = 200_000_000;
static BAIXANDO: AtomicBool = AtomicBool::new(false);
struct Alca(*mut core::ffi::c_void);
impl Alca { fn nova(p: *mut core::ffi::c_void) -> Result<Alca> { if p.is_null() { Err(Error::last_os_error()) } else { Ok(Alca(p)) } } }
impl Drop for Alca { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
fn numero(p: &Alca, qual: u32) -> Option<u32> { let (mut v, mut t) = (0u32, 4u32); unsafe { WinHttpQueryHeaders(p.0, qual | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as *mut _), &mut t, std::ptr::null_mut()).ok()?; } Some(v) }
/// O certificado e conferido pelo Windows, e um redirecionamento para fora do https e recusado por ele.
pub fn buscar(onde: &str, sair: &mut dyn Write, andou: &dyn Fn(f64)) -> Result<()> {
    unsafe {
        let s = Alca::nova(WinHttpOpen(w!("MacBar"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let c = Alca::nova(WinHttpConnect(s.0, w!("github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let p = Alca::nova(WinHttpOpenRequest(c.0, w!("GET"), &windows::core::HSTRING::from(onde), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(p.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(p.0, std::ptr::null_mut())?;
        if numero(&p, WINHTTP_QUERY_STATUS_CODE) != Some(200) { return Err(Error::other("resposta inesperada")); }
        let (total, mut feito) = (numero(&p, WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64, 0u64);
        let mut b = vec![0u8; 1 << 16];
        loop {
            let mut n = 0u32;
            WinHttpReadData(p.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut n)?;
            if n == 0 { break; }
            sair.write_all(&b[..n as usize])?;
            feito += n as u64;
            if feito > MAXIMO { return Err(Error::other("grande demais")); }
            if total > 0 { andou(feito as f64 / total as f64); }
        }
        if total > 0 && feito != total { return Err(Error::other("veio pela metade")); }
        Ok(())
    }
}
/// Poe na pasta os que faltam e devolve quantos. Os que ja estao la podem ter sido ajustados e nao mudam.
pub fn rodar(andou: &dyn Fn(f64)) -> Result<usize> {
    if BAIXANDO.swap(true, SeqCst) { return Err(Error::other("já está baixando")); }
    let arquivo = std::env::temp_dir().join(format!("MacBar-icones-{}.zip", std::process::id()));
    let r = (|| { let mut f = std::fs::File::create(&arquivo)?; buscar(ONDE, &mut f, andou)?; drop(f); por(&arquivo.display().to_string(), &ajustes::pasta().join("icones").display().to_string()) })();
    let _ = std::fs::remove_file(&arquivo);
    BAIXANDO.store(false, SeqCst);
    r
}
/// So o nome do arquivo conta: um caminho dentro do zip nao sai da pasta.
fn por(z: &str, pasta: &str) -> Result<usize> {
    let faltam: Vec<String> = zip::tudo(z, "")?.into_iter().filter(|i| !i.pasta && i.nome.to_lowercase().ends_with(".png") && !std::path::Path::new(pasta).join(&i.nome).exists()).filter_map(|i| Some(i.caminho.strip_prefix(&format!("{z}\\"))?.to_string())).collect();
    if faltam.is_empty() { return Ok(0); }
    Ok(zip::extrair(z, &faltam, pasta, &AtomicBool::new(false), &mut |_| {})?.len())
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Pela internet: so quando pedido.
    #[test] #[ignore] fn baixa_o_comeco() {
        struct Pouco(usize);
        impl Write for Pouco { fn write(&mut self, b: &[u8]) -> Result<usize> { if self.0 == 0 { assert_eq!(&b[..2], b"PK"); } self.0 += b.len(); if self.0 > 1 << 18 { return Err(Error::other("basta")); } Ok(b.len()) } fn flush(&mut self) -> Result<()> { Ok(()) } }
        let mut p = Pouco(0);
        assert_eq!(buscar(ONDE, &mut p, &|_| {}).unwrap_err().to_string(), "basta");
    }
}
