//! Le o texto de uma imagem com o leitor do proprio Windows: nada sai do computador.
use super::imagem::Imagem;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::Result;

/// Nada: falta o leitor no Windows. Demora: fora da linha das janelas.
pub fn ler(i: &Imagem) -> Option<String> {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let m = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    (|| -> Result<String> {
        // Letra pequena de tela sai bem melhor ampliada.
        let teto = OcrEngine::MaxImageDimension()? as f32;
        let k = (if i.h < 1200 && i.w < 2000 { 2.0f32 } else { 1.0 }).min(teto / i.w as f32).min(teto / i.h as f32);
        let l = i.lisa();
        let r = if k == 1.0 { l } else if k < 1.0 { l.reduzir(k as f64) } else { let (w, h) = ((l.w as f32 * k) as u32, (l.h as f32 * k) as u32); Imagem::desenhar(w, h, false, |d| if let Some(b) = d.imagem(l.w, l.h, &l.p) { d.por(&b, crate::tela::area(0.0, 0.0, w as f32, h as f32), 1.0); }).unwrap_or(l) };
        let d = DataWriter::new()?;
        d.WriteBytes(&r.p)?;
        let b = SoftwareBitmap::CreateCopyFromBuffer(&d.DetachBuffer()?, BitmapPixelFormat::Bgra8, r.w as i32, r.h as i32)?;
        let x = m.RecognizeAsync(&b)?.join()?;
        // Chines e japones nao separam as palavras.
        let idioma = m.RecognizerLanguage()?.LanguageTag()?.to_string();
        let junto = idioma.starts_with("zh") || idioma.starts_with("ja");
        let mut t = vec![];
        for n in x.Lines()? { t.push(if junto { n.Words()?.into_iter().filter_map(|p| p.Text().ok()).map(|p| p.to_string()).collect() } else { n.Text()?.to_string() }); }
        Ok(t.join("\r\n").trim_end().to_string())
    })().ok()
}
#[cfg(test)]
mod testes {
    use super::*;
    use crate::tela::*;
    #[test] fn le_o_que_foi_escrito() {
        let i = Imagem::desenhar(500, 90, false, |d| { d.cheio(area(0.0, 0.0, 500.0, 90.0), 0.0, tinta(0xFFFFFFFF)); d.texto("Captura de tela 2026", area(20.0, 10.0, 460.0, 60.0), 26.0, false, Lado::Esq, tinta(0xFF000000)); }).unwrap();
        // Um Windows sem o pacote de idioma nao tem o leitor.
        if let Some(t) = ler(&i) { assert!(t.contains("Captura") && t.contains("2026"), "{t}"); }
    }
}
