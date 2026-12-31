//! A porta do MacFiles separado: quem chamar por ele encontra este aqui. O antigo sai pela mesma porta que o instalador dele usa.
use super::{Pedido, entender};
use crate::ajustes::largo;
use std::io::{Read, Write};
use std::os::windows::io::FromRawHandle;
use std::time::Duration;
use windows::core::PCWSTR;

const PORTA: &str = r"\\.\pipe\MacFiles.Abrir";
// Feitas a mao: a biblioteca inteira do Windows por causa de duas funcoes pesaria na montagem.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateNamedPipeW(nome: PCWSTR, abre: u32, modo: u32, quantos: u32, sai: u32, entra: u32, espera: u32, quem: *const std::ffi::c_void) -> isize;
    fn ConnectNamedPipe(h: isize, o: *mut std::ffi::c_void) -> i32;
    fn WaitNamedPipeW(nome: PCWSTR, espera: u32) -> i32;
    fn GetLastError() -> u32;
}
fn dizer(porta: &str, t: &str) -> bool { std::fs::OpenOptions::new().write(true).open(porta).and_then(|mut f| f.write_all(t.as_bytes())).is_ok() }
/// So pergunta: abrir a porta contaria como um pedido.
fn existe(porta: &str) -> bool { let p = largo(porta); unsafe { WaitNamedPipeW(PCWSTR(p.as_ptr()), 1) != 0 || GetLastError() != 2 } }
/// O que chegou, ou nada se era so alguem olhando.
fn ler(t: &str) -> Option<Pedido> {
    match t.trim_start_matches('\u{FEFF}').split_once('|') {
        Some(("abrir", c)) => Some(entender(c)),
        Some(("mostrar", c)) => { let c = c.trim_matches('"'); Some(match super::pasta::acima(c) { Some(p) if std::path::Path::new(c).exists() => Pedido::Pasta(p, Some(c.into())), _ => entender(c) }) }
        _ => None,
    }
}
fn atender(porta: String, f: impl Fn(Pedido) -> bool + Send + 'static) {
    std::thread::spawn(move || loop {
        let p = largo(&porta);
        // So de entrada, um por vez e so deste computador.
        let h = unsafe { CreateNamedPipeW(PCWSTR(p.as_ptr()), 1, 8, 1, 0, 4096, 0, std::ptr::null()) };
        if h == -1 { std::thread::sleep(Duration::from_millis(500)); continue; }
        let mut a = unsafe { std::fs::File::from_raw_handle(h as *mut _) };
        if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0 && unsafe { GetLastError() } != 535 { continue; }
        let mut v = vec![];
        let _ = (&mut a).take(65536).read_to_end(&mut v);
        if let Some(p) = ler(&String::from_utf8_lossy(&v)) { if !f(p) { return; } }
    });
}
pub fn no_lugar_do_antigo() {
    // Uma vez por programa: o modulo pode fechar e abrir de novo.
    static ATENDENDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ATENDENDO.swap(true, std::sync::atomic::Ordering::SeqCst) { return; }
    if existe(PORTA) { dizer(PORTA, "sair"); for _ in 0..50 { if !existe(PORTA) { break; } std::thread::sleep(Duration::from_millis(100)); } }
    atender(PORTA.into(), |p| {
        if super::aberto() { super::entregar(Box::new(move || super::atender(p))); } else if let Pedido::Pasta(c, e) = p { crate::casa::pasta(&e.unwrap_or(c)); }
        true
    });
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn recebe_os_pedidos_do_antigo() {
        let porta = format!(r"\\.\pipe\MacDesk.Teste.{}", std::process::id());
        assert!(!existe(&porta));
        let (m, v) = std::sync::mpsc::channel();
        let m = std::sync::Mutex::new(m);
        atender(porta.clone(), move |p| m.lock().unwrap().send(p).is_ok());
        for _ in 0..100 { if existe(&porta) { break; } std::thread::sleep(Duration::from_millis(10)); }
        for (t, p) in [("abrir|C:\\Windows", Pedido::Pasta("C:\\Windows".into(), None)), ("mostrar|C:\\Windows", Pedido::Pasta("C:\\".into(), Some("C:\\Windows".into())))] {
            // Entre um pedido e outro a porta se fecha por um instante.
            assert!((0..100).any(|_| { let ok = dizer(&porta, t); if !ok { std::thread::sleep(Duration::from_millis(10)); } ok }));
            assert_eq!(v.recv_timeout(Duration::from_secs(3)).unwrap(), p);
        }
        assert!(ler("sair").is_none() && ler("").is_none());
    }
}
