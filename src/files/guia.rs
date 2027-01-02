//! Uma pasta aberta: o caminho, por onde se passou e a lista. Ler, procurar e vigiar acontecem fora da linha da janela.
use crate::idioma::tr;
use super::lista::Lista;
use super::pasta::{self, COMPUTADOR, Item};
use super::{ajustes, figuras, zip};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::core::HSTRING;

/// As ultimas pastas vistas aparecem na hora, enquanto a leitura nova confere se algo mudou.
#[derive(Default)]
struct Vistas { v: HashMap<String, Vec<Item>>, ordem: VecDeque<String> }
thread_local! { static VISTAS: RefCell<Vistas> = RefCell::default(); }
fn lembrar(c: &str, v: &[Item]) {
    if v.len() > 20000 { return; }
    let c = c.to_lowercase();
    VISTAS.with_borrow_mut(|s| { if s.v.insert(c.clone(), v.to_vec()).is_none() { s.ordem.push_back(c); } while s.ordem.len() > 40 { let x = s.ordem.pop_front().unwrap(); s.v.remove(&x); } });
}
fn vista(c: &str) -> Option<Vec<Item>> { VISTAS.with_borrow(|s| s.v.get(&c.to_lowercase()).cloned()) }
pub fn esquecer_vistas() { VISTAS.set(Vistas::default()); }

/// Como uma pasta se chama para a pessoa.
pub fn titulo(c: &str) -> String {
    if c == COMPUTADOR { return tr("Este computador").into(); }
    let t = c.trim_end_matches('\\');
    let n = t.rsplit('\\').next().unwrap_or(t);
    if t.len() <= 2 { t.into() } else if zip::partir(c).is_some() { n.into() } else { crate::casco::nome_de(c).unwrap_or_else(|| n.into()) }
}
/// "C:" vira "C:\"; as outras ficam sem a barra do fim.
pub fn acertar(c: &str) -> String {
    if c == COMPUTADOR { return c.into(); }
    // Sem a barra, "C:" seria a pasta em que o programa esta.
    if c.len() == 2 && c.ends_with(':') { return format!("{c}\\"); }
    let c = std::path::absolute(c).map_or_else(|_| c.to_string(), |c| c.display().to_string());
    if c.len() > 3 { c.trim_end_matches('\\').into() } else { c }
}
pub fn mesma(a: &str, b: &str) -> bool { a.trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase() }

pub struct Guia {
    pub id: u32, pub lista: Lista, pub caminho: String, pub titulo: String, pub no_zip: bool, pub busca: String, pub problema: String, pub ocupada: bool,
    /// Assim que o item aparecer, comeca a trocar o nome dele.
    pub nomear: bool, pub filtro: Option<Arc<dyn Fn(&Item) -> bool + Send + Sync>>,
    volta: Vec<(String, f32)>, vai: Vec<(String, f32)>, tudo: Vec<Item>, proximo: Option<String>, parar: Arc<AtomicBool>, vigia: Option<Vigia>,
}
impl Drop for Guia { fn drop(&mut self) { self.parar.store(true, SeqCst); } }
impl Guia {
    pub fn nova(c: &str) -> Guia {
        static N: AtomicU32 = AtomicU32::new(1);
        let mut g = Guia { id: N.fetch_add(1, SeqCst), lista: Lista::nova(), caminho: acertar(c), titulo: String::new(), no_zip: false, busca: String::new(), problema: String::new(), ocupada: false, nomear: false, filtro: None, volta: vec![], vai: vec![], tudo: vec![], proximo: None, parar: Default::default(), vigia: None };
        g.olhar();
        g
    }
    /// Os ajustes de como mostrar.
    pub fn olhar(&mut self) { let l = &mut self.lista; (l.modo, l.icone, l.por, l.desce) = (ajustes::modo(), ajustes::num("IconSize") as f32, ajustes::ordem(), ajustes::sim("Descending")); l.arrumar(); }
    pub fn volta(&self) -> bool { !self.volta.is_empty() }
    pub fn vai(&self) -> bool { !self.vai.is_empty() }
    /// Onde da para criar e mudar arquivos.
    pub fn de_verdade(&self) -> bool { self.caminho != COMPUTADOR && !self.no_zip }

    pub fn ir(&mut self, c: &str, escolher: Option<String>, lembra: bool) {
        let c = acertar(c);
        if lembra && c != self.caminho { self.volta.push((self.caminho.clone(), self.lista.rolou)); self.vai.clear(); }
        self.proximo = escolher;
        self.entrar(c, 0.0);
    }
    pub fn voltar(&mut self) { if let Some((c, y)) = self.volta.pop() { self.vai.push((self.caminho.clone(), self.lista.rolou)); self.proximo = Some(self.caminho.clone()); self.entrar(c, y); } }
    pub fn avancar(&mut self) { if let Some((c, y)) = self.vai.pop() { self.volta.push((self.caminho.clone(), self.lista.rolou)); self.entrar(c, y); } }
    pub fn subir(&mut self) { if let Some(c) = pasta::acima(&self.caminho) { let de = self.caminho.clone(); self.ir(&c, Some(de), true); } }
    fn entrar(&mut self, c: String, y: f32) {
        self.no_zip = zip::partir(&c).is_some();
        (self.titulo, self.caminho, self.nomear) = (titulo(&c), c, false);
        self.busca.clear(); self.problema.clear();
        (self.lista.onde, self.lista.computador) = (false, self.caminho == COMPUTADOR);
        figuras::esquecer();
        let velha = vista(&self.caminho);
        let mantem = velha.is_some();
        self.tudo = velha.unwrap_or_default();
        self.por(false);
        self.lista.rolar_para(y, false);
        self.achar();
        self.vigia = (self.caminho != COMPUTADOR).then(|| Vigia::nova(self.id, &self.caminho));
        self.ler_com(mantem, y);
    }
    fn vez(&mut self) -> Arc<AtomicBool> { self.parar.store(true, SeqCst); self.parar = Default::default(); self.parar.clone() }
    /// Le de novo a pasta atual.
    pub fn ler(&mut self, mantem: bool) { if self.busca.is_empty() { self.ler_com(mantem, self.lista.rolou); } }
    fn ler_com(&mut self, mantem: bool, y: f32) {
        let (parar, id, c) = (self.vez(), self.id, self.caminho.clone());
        self.ocupada = true;
        let ler = move || pasta::ler(&c, ajustes::sim("ShowHidden")).map(|mut v| { pasta::ordenar(&mut v, ajustes::ordem(), ajustes::sim("Descending"), ajustes::junta_de(&c)); v }).map_err(|e| pasta::motivo(&e));
        // Sem janela, como nas fotos e nos testes: na hora.
        if super::apoio() == 0 { let r = ler(); self.chegou(r, mantem, y); return; }
        crate::casa::linha("files", move || { let r = ler(); if !parar.load(SeqCst) { super::entregar(Box::new(move || super::janela::na_guia(id, |g| if !parar.load(SeqCst) { g.chegou(r, mantem, y); }))); } });
    }
    fn chegou(&mut self, r: Result<Vec<Item>, String>, mantem: bool, y: f32) {
        self.ocupada = false;
        let v = match r { Ok(v) => { self.problema.clear(); lembrar(&self.caminho, &v); v } Err(e) => { self.problema = e; vec![] } };
        if !mantem || self.tudo != v { self.tudo = v; self.por(mantem); if !mantem { self.lista.rolar_para(y, false); } }
        self.achar();
    }
    fn achar(&mut self) { if let Some(c) = &self.proximo { if self.lista.escolher_caminho(c) { self.proximo = None; } } }
    /// Escolhe este item agora ou assim que ele aparecer.
    pub fn escolher(&mut self, c: &str, nomear: bool) { self.nomear = nomear; self.proximo = Some(c.into()); self.achar(); }
    /// O item esperado ja esta na lista?
    pub fn achou(&self) -> bool { self.proximo.is_none() }
    fn por(&mut self, mantem: bool) {
        let b = (!self.busca.is_empty() && !self.lista.onde).then(|| self.busca.to_lowercase());
        let v = self.tudo.iter().filter(|i| self.filtro.as_ref().is_none_or(|f| i.pasta || f(i)) && b.as_ref().is_none_or(|b| i.nome.to_lowercase().contains(b))).cloned().collect();
        self.lista.mostrar(v, mantem);
    }
    pub fn filtrar(&mut self, f: Option<Arc<dyn Fn(&Item) -> bool + Send + Sync>>) { self.filtro = f; self.por(true); }
    pub fn reordenar(&mut self) { self.olhar(); pasta::ordenar(&mut self.tudo, ajustes::ordem(), ajustes::sim("Descending"), ajustes::junta_de(&self.caminho)); self.por(true); }

    // ---- Busca: filtra a pasta na hora e, logo depois, procura dentro das outras ----

    pub fn procurar(&mut self, t: &str) {
        let t = t.trim();
        if t == self.busca { return; }
        let parar = self.vez();
        let antes = std::mem::replace(&mut self.busca, t.into());
        self.lista.onde = false;
        if t.is_empty() { self.tudo = vista(&self.caminho).unwrap_or_default(); self.por(false); self.ler(false); return; }
        if !antes.is_empty() { if let Some(v) = vista(&self.caminho) { self.tudo = v; } }
        self.ocupada = false;
        self.por(false);
        if t.chars().count() < 2 { return; }
        self.ocupada = true;
        let (id, raiz, texto, ocultos) = (self.id, self.caminho.clone(), self.busca.clone(), ajustes::sim("ShowHidden"));
        crate::casa::linha("files", move || {
            std::thread::sleep(Duration::from_millis(260));
            if parar.load(SeqCst) { return; }
            let mut primeira = true;
            pasta::buscar(&raiz, &texto, ocultos, &parar, &mut |v| { let (parar, p) = (parar.clone(), std::mem::take(&mut primeira)); super::entregar(Box::new(move || super::janela::na_guia(id, |g| if !parar.load(SeqCst) { g.mais(v, p); }))); });
            super::entregar(Box::new(move || super::janela::na_guia(id, |g| if !parar.load(SeqCst) { if primeira { g.mais(vec![], true); } g.ocupada = false; })));
        });
    }
    fn mais(&mut self, v: Vec<Item>, primeira: bool) {
        if primeira { self.tudo = v; } else { self.tudo.extend(v); }
        self.lista.onde = true;
        pasta::ordenar(&mut self.tudo, ajustes::ordem(), ajustes::sim("Descending"), ajustes::junta_de(&self.caminho));
        self.por(true);
    }
}

/// Avisa quando outro programa muda algo na pasta. Dentro de um zip, vale a pasta onde ele esta.
struct Vigia(isize);
impl Drop for Vigia { fn drop(&mut self) { unsafe { let _ = SetEvent(HANDLE(self.0 as *mut _)); } } }
impl Vigia {
    fn nova(id: u32, c: &str) -> Vigia {
        let c = zip::partir(c).and_then(|z| pasta::acima(&z.0)).unwrap_or(c.into());
        let fim = unsafe { CreateEventW(None, true, false, None).map_or(0, |h| h.0 as isize) };
        if fim != 0 && super::apoio() != 0 {
            // Em uma pasta de rede, ligar o aviso pode demorar.
            crate::casa::linha("files", move || unsafe {
                let f = HANDLE(fim as *mut _);
                if let Ok(a) = FindFirstChangeNotificationW(&HSTRING::from(&c), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES) {
                    while WaitForMultipleObjects(&[f, a], false, INFINITE).0 == 1 {
                        // Uma copia grande avisa sem parar.
                        if WaitForSingleObject(f, 140) == WAIT_OBJECT_0 || !super::entregar(Box::new(move || super::janela::na_guia(id, |g| g.ler(true)))) || FindNextChangeNotification(a).is_err() { break; }
                    }
                    let _ = FindCloseChangeNotification(a);
                }
                WaitForSingleObject(f, INFINITE);
                let _ = CloseHandle(f);
            });
        }
        Vigia(fim)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn lugar(n: &str) -> String { let d = std::env::temp_dir().join(format!("macfiles-guia-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("dentro")).unwrap(); for f in ["a.txt", "b.txt", "dentro\\c.txt"] { std::fs::write(d.join(f), f).unwrap(); } d.display().to_string() }
    #[test] fn anda_volta_e_escolhe_de_onde_veio() {
        crate::ajustes::TESTE.store(true, SeqCst);
        let d = lugar("anda");
        let mut g = Guia::nova(&d);
        g.ir(&format!("{d}\\"), None, false);
        assert_eq!((g.caminho.as_str(), g.lista.itens.len(), g.volta(), g.no_zip), (d.as_str(), 3, false, false));
        g.ir(&format!("{d}\\dentro"), None, true);
        assert!(g.volta() && g.titulo == "dentro" && g.lista.itens.len() == 1);
        g.voltar();
        assert_eq!((g.caminho.as_str(), g.lista.focado().map(|i| i.nome.as_str()), g.vai()), (d.as_str(), Some("dentro"), true));
        g.avancar(); g.subir();
        assert_eq!((g.caminho.as_str(), g.vai()), (d.as_str(), false));
        // O item que ainda nao existe e escolhido quando aparecer.
        let novo = format!("{d}\\novo.txt");
        g.escolher(&novo, true);
        assert!(!g.achou());
        std::fs::write(&novo, "").unwrap();
        g.ler(true);
        assert!(g.achou() && g.nomear && g.lista.focado().unwrap().nome == "novo.txt");
        std::fs::remove_dir_all(&d).unwrap();
        g.ler(true);
        assert_eq!((g.lista.itens.len(), g.problema.as_str()), (0, "Esta pasta não existe mais."));
    }
    #[test] fn filtra_enquanto_se_escreve() {
        crate::ajustes::TESTE.store(true, SeqCst);
        let d = lugar("filtra");
        let mut g = Guia::nova(&d);
        g.ir(&d, None, false);
        g.procurar("B"); assert_eq!(g.lista.itens.len(), 1);
        g.procurar("q"); assert_eq!(g.lista.itens.len(), 0);
        g.procurar(""); assert_eq!(g.lista.itens.len(), 3);
        g.filtrar(Some(Arc::new(|i: &Item| i.nome.starts_with('a')))); assert_eq!(g.lista.itens.len(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn acerta_o_caminho() { assert_eq!((acertar("C:").as_str(), acertar("C:\\Windows\\").as_str(), mesma("c:\\x\\", "C:\\X")), ("C:\\", "C:\\Windows", true)); }
}
