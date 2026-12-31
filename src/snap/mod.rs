//! O MacSnap: captura e gravacao de tela.
#![allow(dead_code)]
pub mod ajustes; pub mod app; pub mod atalhos; pub mod editor; pub mod emenda; mod espelho; pub mod galeria; pub mod grafica; pub mod gravador; pub mod icones; pub mod imagem; pub mod marcas; pub mod leitor; pub mod opcoes; pub mod paineis; pub mod peca; pub mod rolagem; pub mod som; pub mod tomada; pub mod veu; pub mod vidro;

/// Cada janela do MacSnap em uma imagem, sem abrir nenhuma.
pub fn fotos(destino: &str, claro: bool, k: f32) {
    ajustes::mudar("Theme", crate::json::J::Txt(if claro { "Light" } else { "Dark" }.into()));
    let tela = imagem::Imagem::desenhar(1600, 1000, false, |d| { use crate::tela::*; marcas::degrade(d, area(0.0, 0.0, 1600.0, 1000.0), 0.0, (0xFF2B5876, 0xFF4E4376)); d.cheio(area(200.0, 150.0, 900.0, 550.0), 10.0, tinta(0xFFF4F4F6)); for i in 0..9 { d.texto("Documentos de exemplo para a foto do editor", area(240.0, 190.0 + i as f32 * 50.0, 700.0, 30.0), 16.0, i == 0, Lado::Esq, tinta(0xFF303034)); } });
    let Some(t) = tela else { return };
    for r in [veu::fotos(destino, t.clone(), k), paineis::fotos(destino, k), paineis::foto_da_pergunta(destino, k), opcoes::fotos(destino, k), editor::fotos(destino, t.recortar(200, 150, 1100, 620), k)] { if let Err(e) = r { println!("{e:?}"); } }
}

#[cfg(test)]
mod testes {
    /// De verdade, com a tela ligada: `cargo test ensaio_real -- --ignored`. Tudo vai para a pasta temporaria e sai no fim.
    #[test] #[ignore] fn ensaio_real() {
        use super::*;
        use std::sync::Arc;
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        crate::ajustes::TESTE.store(true, std::sync::atomic::Ordering::SeqCst);
        let m = tomada::sob_o_mouse();
        let i = tomada::pegar(m.area, true).expect("tela");
        assert_eq!((i.w as i32, i.h as i32), (tomada::larg(m.area), tomada::alt(m.area)));
        assert!(i.p.chunks_exact(4).any(|p| p[..3] != i.p[..3]), "tela de uma cor so");
        let t = imagem::Imagem::desenhar(700, 120, false, |d| { use crate::tela::*; d.cheio(area(0.0, 0.0, 700.0, 120.0), 0.0, tinta(0xFFFFFFFF)); d.texto("Captura de teste 2026", area(20.0, 20.0, 660.0, 80.0), 40.0, true, Lado::Esq, tinta(0xFF000000)); }).unwrap();
        let lido = leitor::ler(&t);
        println!("leitor: {lido:?}");
        assert!(lido.is_none_or(|t| t.contains("teste 2026")));
        let r = windows::Win32::Foundation::RECT { left: m.area.left + 100, top: m.area.top + 100, right: m.area.left + 741, bottom: m.area.top + 461 };
        for gif in [false, true] {
            let c = std::env::temp_dir().join(format!("macsnap-ensaio-{}.{}", std::process::id(), if gif { "gif" } else { "mp4" })).to_string_lossy().to_string();
            let g = Arc::new(gravador::Gravacao::nova(r, m, c.clone(), gif, 30, true, false, true));
            let q = g.clone();
            let h = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(3)); q.terminar(); });
            let i = g.rodar();
            let _ = h.join();
            let b = std::fs::read(&c).unwrap_or_default();
            let _ = std::fs::remove_file(&c);
            println!("gif {gif}: {} bytes, primeira imagem {:?}", b.len(), i.as_ref().map(|i| i.as_ref().map(|i| (i.w, i.h))));
            assert!(i.is_ok_and(|i| i.is_some()));
            assert!(if gif { b.starts_with(b"GIF89a") && b.ends_with(b";") } else { &b[4..8] == b"ftyp" && b.windows(4).any(|v| v == b"moov") });
        }
    }
}
