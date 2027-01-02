//! Onde a busca procura: programas, ajustes, arquivos e contas. Tudo daqui mesmo: so a linha "Buscar na web" sai do computador, e so quando escolhida.
use crate::idioma::{tr, trf};
use super::nomes::simples;
use super::{ajustes, avisos, programas};
use crate::casco;
use crate::json::J;
use std::path::Path;
use std::sync::{Arc, Mutex};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;
use windows::core::{BSTR, GUID, HSTRING, PCWSTR, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { Conta, Timer, App, Ajuste, Arquivo, Web }
/// `chave`: o que abrir. Em uma conta, o resultado.
#[derive(Clone, PartialEq, Debug)]
pub struct Achado { pub tipo: Tipo, pub chave: String, pub nome: String, pub detalhe: String }
fn achado(tipo: Tipo, chave: impl Into<String>, nome: impl Into<String>, detalhe: impl Into<String>) -> Achado { Achado { tipo, chave: chave.into(), nome: nome.into(), detalhe: detalhe.into() } }

// ---- Programas ----

/// `plano`: o nome em minusculas e sem acento. `mais`: outras palavras que o acham.
#[derive(Clone)]
pub struct App { pub a: Achado, plano: String, mais: &'static str }
static APPS: Mutex<Option<Arc<Vec<App>>>> = Mutex::new(None);
/// Os da ultima leitura.
pub fn apps() -> Arc<Vec<App>> { APPS.lock().unwrap().clone().unwrap_or_default() }
/// No lugar do Explorador atende o MacFiles.
pub fn certa(chave: &str) -> String { if chave.eq_ignore_ascii_case("Microsoft.Windows.Explorer") { programas::explorer() } else { chave.into() } }
fn app(chave: &str, nome: &str, mais: &'static str) -> App { App { a: achado(Tipo::App, chave, nome, tr("Aplicativo")), plano: simples(nome.trim()), mais } }
/// Le a lista do menu Iniciar do Windows, em ordem alfabetica. Leva alguns decimos de segundo.
pub fn ler_apps() -> Arc<Vec<App>> {
    let mut v = vec![];
    let _ = (|| -> Result<()> { unsafe {
        let e: IEnumShellItems = casco::item("shell:AppsFolder")?.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let (mut i, mut n) = ([None], 0);
            if e.Next(&mut i, Some(&mut n)).is_err() || n == 0 { return Ok(()); }
            let Some(i) = i[0].take() else { return Ok(()) };
            let t = |q| -> String { let Ok(p) = IShellItem::GetDisplayName(&i, q) else { return String::new() }; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const _)); s };
            let (nome, chave) = (t(SIGDN_NORMALDISPLAY), t(SIGDN_PARENTRELATIVEPARSING));
            if nome.trim().is_empty() || chave.trim().is_empty() || chave.to_lowercase().starts_with("http") { continue; }
            v.push(if certa(&chave) == chave { app(&chave, &nome, "") } else { app(&certa(&chave), "MacFiles", "explorador explorer arquivos pastas") });
        }
    } })();
    // Os que moram aqui dentro ficam no lugar dos separados de mesmo nome.
    for (m, nome, mais) in [("task", "MacTask", "gerenciador tarefas processos"), ("tv", "MacTV", "telas cenarios monitores"), ("snap", "MacSnap", "captura print tela gravar"), ("", "MacView", "fotos imagens videos")] {
        if !m.is_empty() && !crate::casa::ligado(m) { continue; }
        v.retain(|a| a.a.nome != nome);
        v.push(app(&format!("macdesk:{nome}"), nome, mais));
    }
    v.sort_by(|a, b| a.plano.cmp(&b.plano));
    let v = Arc::new(v);
    if !v.is_empty() { *APPS.lock().unwrap() = Some(v.clone()); }
    v
}
impl App { pub fn desinstala(&self) -> bool { ["uninstall", "desinstal"].iter().any(|d| self.plano.contains(d)) } }
/// A letra do grupo; numeros e simbolos ficam juntos.
pub fn letra(nome: &str) -> char { simples(nome.trim()).chars().next().filter(|c| c.is_alphabetic()).map_or('#', |c| c.to_uppercase().next().unwrap_or(c)) }
/// O executavel por tras de um item da lista. Nada para os da loja e para os sites instalados pelo navegador.
pub fn alvo(chave: &str) -> Option<String> {
    if chave.starts_with("macdesk:") || programas::e_explorer(chave) { return None; }
    if chave.contains(":\\") { let a = programas::arquivo(chave); return Path::new(&a).is_file().then_some(a); }
    if chave.contains('!') || chave.contains("_crx_") { return None; }
    let (a, args) = programas::ligacao(&format!("shell:AppsFolder\\{chave}"));
    Path::new(&a).is_file().then(|| programas::desembrulhar(&a, &args))
}

// ---- Ajustes ----

const PAGINAS: &[(&str, &str, &str)] = &[
    ("display", "Tela", "monitor resolucao escala brilho hdr"), ("nightlight", "Luz noturna", "tela azul"), ("sound", "Som", "audio volume microfone"), ("apps-volume", "Mixer de volume", "som audio"), ("notifications", "Notificações", "avisos nao perturbe"),
    ("powersleep", "Energia e suspensão", "bateria economia"), ("storagesense", "Armazenamento", "disco espaco limpar"), ("multitasking", "Multitarefas", "janelas ajustar"), ("clipboard", "Área de transferência", "copiar colar"),
    ("about", "Sobre este PC", "sistema versao nome processador memoria"), ("bluetooth", "Bluetooth", "dispositivos fone"), ("printers", "Impressoras e scanners", ""), ("mousetouchpad", "Mouse", "ponteiro cursor"), ("typing", "Digitação", "teclado"),
    ("network-wifi", "Wi-Fi", "rede internet"), ("network", "Rede e internet", "ethernet"), ("network-vpn", "VPN", "rede"), ("network-mobilehotspot", "Hotspot móvel", "compartilhar internet"), ("network-proxy", "Proxy", "rede"),
    ("personalization-background", "Tela de fundo", "papel de parede wallpaper"), ("colors", "Cores", "tema escuro claro modo"), ("themes", "Temas", ""), ("lockscreen", "Tela de bloqueio", ""), ("fonts", "Fontes", "letras"),
    ("appsfeatures", "Aplicativos instalados", "desinstalar remover programas"), ("defaultapps", "Aplicativos padrão", "navegador"), ("startupapps", "Aplicativos de inicialização", "iniciar"), ("yourinfo", "Suas informações", "conta foto"),
    ("signinoptions", "Opções de entrada", "senha pin digital"), ("dateandtime", "Data e hora", "relogio fuso"), ("regionlanguage", "Idioma e região", "teclado portugues"), ("gaming-gamemode", "Modo de jogo", "games"), ("easeofaccess", "Acessibilidade", ""),
    ("privacy", "Privacidade e segurança", "permissoes"), ("windowsdefender", "Segurança do Windows", "antivirus firewall"), ("windowsupdate", "Windows Update", "atualizar atualizacao"), ("recovery", "Recuperação", "restaurar formatar"),
];

// ---- A busca ----

/// Quanto menor, melhor; 99 e nada a ver.
fn nota(nome: &str, q: &str) -> f32 {
    if nome.starts_with(q) { return if nome.len() == q.len() { 0.0 } else { 1.0 }; }
    let p: Vec<&str> = nome.split([' ', '-', '.', '_', '(', '+']).filter(|p| !p.is_empty()).collect();
    if p.iter().any(|p| p.starts_with(q)) { return 2.0; }
    let n = q.chars().count();
    // "vsc" acha o Visual Studio Code.
    if n > 1 && p.iter().filter_map(|p| p.chars().next()).collect::<String>().starts_with(q) { return 3.0; }
    let v: Vec<&str> = q.split_whitespace().collect();
    if v.len() > 1 && v.iter().all(|v| p.iter().any(|p| p.starts_with(v))) { return 3.5; }
    if n > 2 && nome.contains(q) { 6.0 } else { 99.0 }
}
/// Contas, programas e ajustes: na hora.
pub fn rapidos(texto: &str, apps: &[App], usados: &[Achado]) -> Vec<(&'static str, Achado)> {
    let q = simples(texto.trim());
    if q.is_empty() { return vec![]; }
    let mut r = vec![];
    if let Some(v) = conta(texto) { r.push(("Resultado", achado(Tipo::Conta, numero(v, false), numero(v, true), tr("Calculadora")))); }
    r.extend(super::timer::achar(texto).into_iter().map(|a| ("Timer", a)));
    let mut v: Vec<(f32, &App)> = apps.iter().map(|a| (nota(&a.plano, &q).min(if a.mais.is_empty() { 99.0 } else { nota(a.mais, &q) + 4.0 }) - if usados.iter().any(|u| u.chave == a.a.chave) { 0.5 } else { 0.0 } + if a.desinstala() { 5.0 } else { 0.0 }, a)).filter(|a| a.0 < 50.0).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.plano.len().cmp(&b.1.plano.len())));
    r.extend(v.into_iter().take(6).map(|a| ("Aplicativos", a.1.a.clone())));
    if q.chars().count() > 1 {
        let mut v: Vec<(f32, &(&str, &str, &str))> = PAGINAS.iter().map(|p| (nota(&simples(p.1), &q).min(nota(&simples(tr(p.1)), &q)).min(nota(p.2, &q) + 4.0), p)).filter(|p| p.0 < 50.0).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        r.extend(v.into_iter().take(3).map(|p| ("Ajustes", achado(Tipo::Ajuste, p.1.0, tr(p.1.1), tr("Ajustes do Windows")))));
    }
    r
}
pub fn na_web(texto: &str) -> Achado { let q: String = texto.trim().bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); achado(Tipo::Web, format!("https://www.google.com/search?q={q}"), trf("Buscar “{0}” na web", &[texto.trim()]), tr("Abre no navegador")) }

/// So letras e numeros entram na consulta: nada do que se digita muda o sentido dela.
fn consulta(texto: &str) -> Option<String> {
    let v: Vec<String> = texto.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(|p| format!("CONTAINS(System.FileName, '\"{p}*\"')")).collect();
    if texto.chars().filter(|c| c.is_alphanumeric()).count() < 2 { return None; }
    Some(format!("SELECT TOP 8 System.ItemPathDisplay FROM SystemIndex WHERE SCOPE='file:' AND {} ORDER BY System.DateModified DESC", v.join(" AND ")))
}
fn pedir(o: &IDispatch, nome: &str, jeito: DISPATCH_FLAGS, args: &mut [VARIANT]) -> Result<VARIANT> {
    let (n, mut id, mut r) = (HSTRING::from(nome), 0, VARIANT::default());
    // Do ultimo para o primeiro.
    args.reverse();
    unsafe {
        o.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(n.as_ptr()), 1, 0, &mut id)?;
        o.Invoke(id, &GUID::zeroed(), 0, jeito, &DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() }, Some(&mut r), None, None)?;
    }
    Ok(r)
}
/// Pelo indice do proprio Windows, os mais novos primeiro. Pode demorar: nunca na linha das janelas.
pub fn arquivos(texto: &str) -> Vec<Achado> {
    let Some(q) = consulta(texto) else { return vec![] };
    let mut v = vec![];
    // Com o indice desligado, nada.
    let _ = (|| -> Result<()> { unsafe {
        let c: IDispatch = CoCreateInstance(&CLSIDFromProgID(&HSTRING::from("ADODB.Connection"))?, None, CLSCTX_ALL)?;
        pedir(&c, "Open", DISPATCH_METHOD, &mut [VARIANT::from("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")])?;
        let r = (|| -> Result<()> {
            let l = IDispatch::try_from(&pedir(&c, "Execute", DISPATCH_METHOD, &mut [VARIANT::from(q.as_str())])?)?;
            while !bool::try_from(&pedir(&l, "EOF", DISPATCH_PROPERTYGET, &mut [])?)? {
                let campos = IDispatch::try_from(&pedir(&l, "Fields", DISPATCH_PROPERTYGET, &mut [])?)?;
                let campo = IDispatch::try_from(&pedir(&campos, "Item", DISPATCH_PROPERTYGET, &mut [VARIANT::from(0i32)])?)?;
                if let Ok(c) = BSTR::try_from(&pedir(&campo, "Value", DISPATCH_PROPERTYGET, &mut [])?) { v.push(arquivo(&c.to_string())); }
                pedir(&l, "MoveNext", DISPATCH_METHOD, &mut [])?;
            }
            Ok(())
        })();
        let _ = pedir(&c, "Close", DISPATCH_METHOD, &mut []);
        r
    } })();
    v
}
pub fn arquivo(caminho: &str) -> Achado { achado(Tipo::Arquivo, caminho, crate::obra::nome(caminho), onde(caminho)) }
fn onde(caminho: &str) -> String {
    let p = Path::new(caminho).parent().map(|p| p.display().to_string()).unwrap_or_default();
    let casa = std::env::var("USERPROFILE").unwrap_or_default();
    match p.get(..casa.len()) { Some(c) if !casa.is_empty() && c.eq_ignore_ascii_case(&casa) => format!("~{}", &p[casa.len()..]), _ => p }
}
/// Os ultimos arquivos abertos, pelos atalhos que o Windows guarda. Pastas e a rede, que pode demorar, ficam de fora.
pub fn abertos_ha_pouco(quantos: usize) -> Vec<Achado> {
    let Some(d) = casco::pasta_conhecida(&FOLDERID_Recent) else { return vec![] };
    let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut v: Vec<Achado> = vec![];
    for (_, c) in l.into_iter().take(40) {
        if v.len() >= quantos { break; }
        let a = programas::ligacao(&c.display().to_string()).0;
        if a.is_empty() || a.starts_with("\\\\") || v.iter().any(|x| x.chave.eq_ignore_ascii_case(&a)) || !Path::new(&a).is_file() { continue; }
        v.push(arquivo(&a));
    }
    v
}

// ---- O que ja foi aberto pela busca ----

fn data(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b)?.parse::<i64>().ok();
    let (a, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let dias = crate::files::pasta::dias(a, m, d);
    // "+03:00" no fim: a hora escrita e a do lugar.
    let fuso = t.get(19..).and_then(|r| { let i = r.find(['+', '-'])?; let s = if r.as_bytes()[i] == b'-' { -1 } else { 1 }; Some(s * (r.get(i + 1..i + 3)?.parse::<i64>().ok()? * 60 + r.get(i + 4..i + 6)?.parse::<i64>().ok()?)) }).unwrap_or(0);
    Some((dias * 86400 + n(11, 13)? * 3600 + (n(14, 16)? - fuso) * 60 + n(17, 19)? + 11_644_473_600) * 10_000_000)
}
fn escrita(agora: u64) -> String {
    use windows::Win32::{Foundation::*, System::Time::FileTimeToSystemTime};
    let mut s = SYSTEMTIME::default();
    unsafe { let _ = FileTimeToSystemTime(&FILETIME { dwLowDateTime: agora as u32, dwHighDateTime: (agora >> 32) as u32 }, &mut s); }
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond)
}
/// O achado e ha quanto tempo.
pub fn lembrados() -> Vec<(Achado, String)> {
    let Some(J::Lista(v)) = ajustes::ler("buscas.json") else { return vec![] };
    let agora = crate::files::pasta::agora() as i64;
    v.iter().filter_map(|j| {
        let t = |c: &str| j.em(c).and_then(|t| t.txt()).unwrap_or("").to_string();
        let chave = certa(&t("Key"));
        let (tipo, nome, detalhe) = match t("Kind").as_str() {
            "App" => (Tipo::App, if programas::e_explorer(&chave) { "MacFiles".into() } else { t("Name") }, tr("Aplicativo").into()),
            "Setting" => (Tipo::Ajuste, PAGINAS.iter().find(|p| p.0 == chave).map_or(t("Name"), |p| tr(p.1).into()), tr("Ajustes do Windows").into()),
            "File" => (Tipo::Arquivo, t("Name"), t("Detail")), _ => return None };
        Some((Achado { tipo, chave, nome, detalhe }, data(&t("When")).map_or(String::new(), |q| avisos::faz(agora, q))))
    }).collect()
}
fn lembrar(a: &Achado) {
    let tipo = match a.tipo { Tipo::App => "App", Tipo::Ajuste => "Setting", Tipo::Arquivo => "File", _ => return };
    let t = |t: &str| J::Txt(t.into());
    let mut v = match ajustes::ler("buscas.json") { Some(J::Lista(v)) => v, _ => vec![] };
    v.retain(|j| j.em("Key").and_then(|k| k.txt()).is_none_or(|k| certa(k) != a.chave));
    v.insert(0, J::Obj(vec![("Kind".into(), t(tipo)), ("Key".into(), t(&a.chave)), ("Name".into(), t(&a.nome)), ("Detail".into(), t(&a.detalhe)), ("When".into(), t(&escrita(crate::files::pasta::agora())))]));
    v.truncate(10);
    ajustes::gravar("buscas.json", &J::Lista(v));
}
pub fn esquecer() { ajustes::gravar("buscas.json", &J::Lista(vec![])); }
/// `anota`: entra nos recentes da busca.
pub fn abrir(a: &Achado, anota: bool) {
    if anota { lembrar(a); }
    match a.tipo {
        Tipo::App => programas::abrir(&a.chave),
        Tipo::Ajuste => casco::abrir(&format!("ms-settings:{}", a.chave)),
        Tipo::Arquivo if Path::new(&a.chave).is_dir() => programas::abrir(&a.chave),
        Tipo::Arquivo | Tipo::Web => casco::abrir(&a.chave),
        Tipo::Timer => super::timer::fazer(&a.chave),
        Tipo::Conta => unsafe { crate::janela::copiar_texto(Default::default(), &a.chave) },
    }
}

// ---- Contas ----

/// + - * / ^ ( ) e porcentagem, com virgula ou ponto. Nada se o texto nao for uma conta.
fn conta(texto: &str) -> Option<f64> {
    let t: String = texto.chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' => '*', '÷' => '/', c => c }).collect();
    let t = t.trim_end_matches('=');
    let t = if t.contains(',') { t.replace('.', "").replace(',', ".") } else { t.into() };
    if t.len() > 100 || !t.contains(|c: char| c.is_ascii_digit()) || !t.trim_start_matches('-').contains(['+', '-', '*', '/', '^', '%']) || t.contains(|c: char| !c.is_ascii_digit() && !"+-*/^%().".contains(c)) { return None; }
    let mut c = Conta(t.as_bytes(), 0);
    let v = c.soma()?;
    (c.1 == c.0.len() && v.is_finite()).then_some(v)
}
struct Conta<'a>(&'a [u8], usize);
impl Conta<'_> {
    fn pega(&mut self, c: u8) -> bool { let s = self.0.get(self.1) == Some(&c); self.1 += s as usize; s }
    fn soma(&mut self) -> Option<f64> { let mut v = self.vezes()?; loop { if self.pega(b'+') { v += self.vezes()?; } else if self.pega(b'-') { v -= self.vezes()?; } else { return Some(v); } } }
    fn vezes(&mut self) -> Option<f64> { let mut v = self.sinal()?; loop { if self.pega(b'*') { v *= self.sinal()?; } else if self.pega(b'/') { v /= self.sinal()?; } else { return Some(v); } } }
    fn sinal(&mut self) -> Option<f64> { if self.pega(b'-') { Some(-self.sinal()?) } else if self.pega(b'+') { self.sinal() } else { self.potencia() } }
    fn potencia(&mut self) -> Option<f64> { let mut v = self.atomo()?; while self.pega(b'%') { v /= 100.0; } if self.pega(b'^') { Some(v.powf(self.sinal()?)) } else { Some(v) } }
    fn atomo(&mut self) -> Option<f64> {
        if self.pega(b'(') { let v = self.soma()?; return self.pega(b')').then_some(v); }
        let de = self.1;
        while self.0.get(self.1).is_some_and(|c| c.is_ascii_digit() || *c == b'.') { self.1 += 1; }
        std::str::from_utf8(&self.0[de..self.1]).ok()?.parse().ok()
    }
}
/// Ate dez casas, com virgula; `milhar` separa de tres em tres.
fn numero(v: f64, milhar: bool) -> String {
    let t = format!("{v:.10}");
    let (i, f) = t.split_once('.').unwrap_or((&t, ""));
    let f = f.trim_end_matches('0');
    let (s, i) = i.strip_prefix('-').map_or(("", i), |i| (if i == "0" && f.is_empty() { "" } else { "-" }, i));
    let i = if milhar { i.chars().enumerate().flat_map(|(n, c)| { let p = n > 0 && (i.len() - n) % 3 == 0; p.then_some('.').into_iter().chain([c]) }).collect() } else { i.to_string() };
    if f.is_empty() { format!("{s}{i}") } else { format!("{s}{i},{f}") }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn faz_contas() {
        for (t, r) in [("2+3*4", Some(14.0)), ("(2+3)*4=", Some(20.0)), ("2^3^2", Some(512.0)), ("-2^2", Some(-4.0)), ("200*15%", Some(30.0)), ("1.234,5+0,5", Some(1235.0)), ("1/0", None), ("-5", None), ("42", None), ("2+", None), ("a+1", None), ("(1+2", None), ("1.2.3+1", None)] { assert_eq!(conta(t), r, "{t}"); }
        assert_eq!([numero(1234567.5, true), numero(1234567.5, false), numero(-0.0, true), numero(-1000.0, true), numero(0.1 + 0.2, true), numero(100.0, true)], ["1.234.567,5", "1234567,5", "0", "-1.000", "0,3", "100"]);
    }
    #[test] fn da_notas() {
        let n = |a: &str, q: &str| nota(&simples(a), &simples(q));
        assert_eq!([n("Discord", "discord"), n("Discord", "dis"), n("Google Chrome", "chr"), n("Visual Studio Code", "vsc"), n("Adobe Photoshop 2025", "ado 2025"), n("Discord", "cor"), n("Discord", "x")], [0.0, 1.0, 2.0, 3.0, 3.5, 6.0, 99.0]);
        let v = [app("a", "Calculadora", ""), app("b", "Calendário", ""), app("c", "Desinstalar Calc", ""), app("d", "MacFiles", "explorador arquivos")];
        let r = |q: &str, u: &[Achado]| rapidos(q, &v, u).into_iter().filter(|a| a.0 == "Aplicativos").map(|a| a.1.chave).collect::<String>();
        assert_eq!((r("cal", &[]), r("cal", &[v[1].a.clone()]), r("explorador", &[])), ("bac".into(), "bac".into(), "d".into()));
        assert_eq!(rapidos("papel de parede", &v, &[])[0].1.chave, "personalization-background");
        assert_eq!((letra("Élan"), letra("7-Zip")), ('E', '#'));
    }
    #[test] fn a_consulta_nao_deixa_passar_nada() {
        let q = consulta("rel'); DROP \"x*").unwrap();
        assert!(q.contains("\"rel*\"") && q.contains("\"DROP*\"") && !q.contains(';') && q.matches('\'').count() == 8, "{q}");
        assert!(consulta("a").is_none() && consulta("'\"").is_none());
        assert_eq!(na_web("a b&ç").chave, "https://www.google.com/search?q=a%20b%26%C3%A7");
    }
    #[test] fn a_data_vai_e_volta() {
        let a = 134_112_345_670_000_000u64;
        assert_eq!(data(&escrita(a)).unwrap(), a as i64 / 10_000_000 * 10_000_000);
        assert_eq!(data("2026-12-30T10:00:00.1234567-03:00"), data("2026-12-30T13:00:00+00:00"));
        assert_eq!(data("x"), None);
    }
    /// So le, e so conta.
    #[test] fn le_deste_computador() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let c = std::time::Instant::now();
        let v = ler_apps();
        println!("{} programas em {} ms", v.len(), c.elapsed().as_millis());
        assert!(v.len() > 10 && v.iter().any(|a| a.a.nome == "MacFiles") && v.windows(2).all(|p| p[0].plano <= p[1].plano));
        let c = std::time::Instant::now();
        println!("{} arquivos no indice em {} ms, {} abertos ha pouco", arquivos("exe").len(), c.elapsed().as_millis(), abertos_ha_pouco(6).len());
    }
}
