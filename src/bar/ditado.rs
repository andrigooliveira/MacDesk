//! O nosso Win+H: o que se fala vira texto na janela em uso. Quem entende a fala e o servico do Windows, o mesmo do ditado dele.
use crate::idioma::tr;
use super::{letreiro, tecla};
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::Globalization::Language;
use windows::Media::SpeechRecognition::*;
use windows::core::{HSTRING, Result};

pub const FIGURA: &str = "\u{E720}"; const LARGO: f32 = 460.0;
enum Fala { Ouvi(String), Talvez(String), Fim }
static PARA: Mutex<Option<Sender<Fala>>> = Mutex::new(None);
fn dizer(t: String, fica: u32) { super::entregar(Box::new(move || letreiro::dizer(FIGURA, &t, LARGO, fica, if fica == 0 { Some(alternar) } else { None }))); }
/// So o fim cabe na plaqueta.
fn cauda(t: &str) -> String { let n = t.chars().count(); if n <= 52 { t.into() } else { format!("…{}", t.chars().skip(n - 52).collect::<String>()) } }
/// Liga, ou termina o que esta ouvindo.
pub fn alternar() {
    let mut p = PARA.lock().unwrap();
    if let Some(s) = p.as_ref() && s.send(Fala::Fim).is_ok() { return; }
    let (manda, r) = channel();
    *p = Some(manda.clone());
    drop(p);
    crate::casa::linha("bar", move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        dizer(tr("Preparando o microfone…").into(), 0);
        let fim = (|| -> Result<()> {
            let (o, s) = ouvir(manda)?;
            dizer(tr("Ouvindo…").into(), 0);
            while let Ok(f) = r.recv() {
                match f { Fala::Ouvi(t) => { let t = t.trim(); if !t.is_empty() { tecla::escrever(&format!("{t} ")); dizer(cauda(t), 0); } } Fala::Talvez(t) => dizer(cauda(&t), 0), Fala::Fim => break }
            }
            // O resto da ultima frase ainda chega.
            let _ = s.StopAsync().and_then(|a| a.join());
            while let Ok(f) = r.recv_timeout(Duration::from_millis(200)) { if let Fala::Ouvi(t) = f { tecla::escrever(&format!("{} ", t.trim())); } }
            let _ = o.Close();
            Ok(())
        })();
        *PARA.lock().unwrap() = None;
        match fim { Ok(()) => { super::entregar(Box::new(letreiro::calar)); } Err(e) => dizer(explicar(e.code().0 as u32).into(), 4500) }
    });
}
fn explicar(c: u32) -> &'static str {
    match c { 0x80045509 => tr("Ligue a fala online em Privacidade, no Windows"), 0x80070005 | 0x800455A0 => tr("O Windows não liberou o microfone"), 0x80070490 | 0x80131505 | 0x800455BC => tr("Falta instalar a fala em português em Idioma e região"), _ => tr("O ditado do Windows não respondeu") }
}
fn preparar() -> Result<SpeechRecognizer> {
    let o = Language::CreateLanguage(&HSTRING::from("pt-BR")).and_then(|l| SpeechRecognizer::Create(&l)).or_else(|_| SpeechRecognizer::new())?;
    o.Constraints()?.Append(&SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, &HSTRING::new())?)?;
    Ok(o)
}
fn ouvir(manda: Sender<Fala>) -> Result<(SpeechRecognizer, SpeechContinuousRecognitionSession)> {
    let o = preparar()?;
    o.CompileConstraintsAsync()?.join()?;
    let s = o.ContinuousRecognitionSession()?;
    let (a, b, c) = (manda.clone(), manda.clone(), manda);
    s.ResultGenerated(&TypedEventHandler::new(move |_, e: windows::core::Ref<SpeechContinuousRecognitionResultGeneratedEventArgs>| { if let Some(e) = e.as_ref() { let r = e.Result()?; if r.Confidence()? != SpeechRecognitionConfidence::Rejected { let _ = a.send(Fala::Ouvi(r.Text()?.to_string())); } } Ok(()) }))?;
    o.HypothesisGenerated(&TypedEventHandler::new(move |_, e: windows::core::Ref<SpeechRecognitionHypothesisGeneratedEventArgs>| { if let Some(e) = e.as_ref() { let _ = b.send(Fala::Talvez(e.Hypothesis()?.Text()?.to_string())); } Ok(()) }))?;
    // Um tempo em silencio tambem termina.
    s.Completed(&TypedEventHandler::new(move |_, _| { let _ = c.send(Fala::Fim); Ok(()) }))?;
    s.StartAsync()?.join()?;
    Ok((o, s))
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn so_o_fim_da_frase() { assert_eq!(cauda("olá"), "olá"); let t = cauda(&"á".repeat(80)); assert!(t.starts_with('…') && t.chars().count() == 53); }
    /// Nao liga o microfone.
    #[test] fn o_windows_tem_o_ditado() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } match preparar() { Ok(_) => println!("ditado: ha"), Err(e) => println!("ditado: {e}") } }
}
