//! Os Ajustes do MacBar: as secoes de um lado e as linhas de cada uma do outro. Tudo vale na hora; o arquivo so e gravado quando a mao para.
use super::{CASA, ajustes, copia, desenhos, dock, iniciar, nomes, tecla, topo, trocar};
use crate::casa::{self, Pedido};
use crate::files::campo::{Campo, Fez};
use crate::files::escolher::Escolha;
use crate::json::J;
use crate::snap::peca::*;
use crate::snap::tomada::{self, alt, larg};
use crate::tela::*;
use std::cell::Cell;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const LADO: f32 = 214.0; const LINHA: f32 = 38.0; const LARGO: f32 = 900.0; const ALTO: f32 = 660.0; const TOPO: f32 = 58.0;
const ABAS: [(&str, &str); 10] = [("Geral", "gear"), ("Módulos", "apps"), ("Iniciar", "start"), ("Visual do iniciar", "plate"), ("Dock", "dock"), ("Visual da dock", "palette"), ("Uso da dock", "cursor"), ("Barra", "menu"), ("Visual da barra", "brush"), ("Atalhos", "keyboard")];
const CORES: [(&str, u32); 8] = [("Automática", 0), ("Preto", 0xFF000000), ("Branco", 0xFFFFFFFF), ("Azul", 0xFF0A84FF), ("Roxo", 0xFFBF5AF2), ("Rosa", 0xFFFF375F), ("Laranja", 0xFFFF9F0A), ("Verde", 0xFF30D158)];
const VELOZ: [(&str, f32); 4] = [("Suave", 500.0), ("Normal", 300.0), ("Rápida", 200.0), ("Relâmpago", 120.0)];
const GENIOS: [&str; 3] = ["GenieOpenTime", "GenieMinimizeTime", "GenieCloseTime"];
/// O preto da dock nao e puro, para nao sumir em um papel de parede preto.
fn preto(c: &str) -> &'static str { if matches!(c, "ShelfColor" | "IndicatorColor") { "#101012" } else { "#000000" } }
fn valor_da_cor(c: &str, n: usize) -> String { match n { 0 => "Auto".into(), 1 => preto(c).into(), n => format!("#{:06X}", CORES[n].1 & 0xFFFFFF) } }

// ---- Modelos prontos e o de fabrica ----

const DOCK: &[&str] = &["IconSize", "Magnification", "Spacing", "Thickness", "EndSpace", "EdgeGap", "CornerRadius", "Reach", "Blur", "ShelfOpacity", "ShelfColor", "ShowShelfBorder", "Indicator", "IndicatorColor", "IconPlate", "DimClosed", "ShowDivider"];
const DOCK_RESTO: &[&str] = &["DockHiding", "IconPack", "Alignment", "ShowStart", "ShowTrash", "ShowRunning", "ShowNames", "ShowBadges", "DockEverywhere", "ShowWithStart", "SlideTime", "HideDelay", "ClickActive", "MiddleClickOpens", "Bounce", "LockDock", "WindowPreviews", "PreviewDelay", "WindowPeek", "PeekDelay", "Genie", "GenieOpenTime", "GenieMinimizeTime", "GenieCloseTime"];
const BARRA: &[&str] = &["BarHeight", "BarScale", "BarSpacing", "BarEnds", "BarColor", "BarOpacity", "BarBlur", "BarLine", "BarInk"];
const BARRA_RESTO: &[&str] = &["HideBar", "MergeAppMenus", "ShowTray", "ShowBluetooth", "ShowSearch", "ShowControlCenter", "ShowMediaTitle", "ShowSeconds", "BarSystem", "BarAppName", "BarWindowMenu", "BarNetwork", "BarVolume", "BarBattery", "BarMedia", "MediaHover", "MediaChars", "IslandNotices", "IslandMic", "BarDate", "Clock12"];
const INICIO: &[&str] = &["StartColumns", "StartHeight", "StartIcon", "StartSpacing", "StartNames", "StartText", "StartColor", "StartOpacity", "StartCorner", "StartFade"];
const INICIO_RESTO: &[&str] = &["StartPlace", "StartPage", "StartList", "StartRecents", "StartRecentCount", "StartAccount", "StartHome", "StartDocuments", "StartDownloads", "StartGear", "StartPower"];
const VIDRO: &[&str] = &["GlassTint", "GlassBlur", "GlassDepth", "GlassBezel", "GlassDispersion"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum De { Dock, Barra, Inicio }
type Modelo = (&'static str, &'static [(&'static str, &'static str)]);
fn modelos(de: De) -> &'static [Modelo] {
    match de {
        De::Dock => &[("Mac", &[]), ("Compacta", &[("IconSize", "38"), ("Spacing", "6"), ("Thickness", "62"), ("EndSpace", "20"), ("EdgeGap", "4"), ("CornerRadius", "16"), ("Magnification", "0.35")]),
            ("Minimalista", &[("Blur", "false"), ("ShelfOpacity", "0"), ("ShowShelfBorder", "false"), ("ShowDivider", "false"), ("Indicator", "Line"), ("Spacing", "14")]),
            ("Windows 11", &[("IconSize", "40"), ("Magnification", "0"), ("Spacing", "8"), ("Thickness", "66"), ("CornerRadius", "10"), ("EdgeGap", "8"), ("Indicator", "Line"), ("IndicatorColor", "#0A84FF")])],
        De::Barra => &[("Mac", &[]), ("Compacta", &[("BarHeight", "24"), ("BarScale", "0.9"), ("BarSpacing", "6")]), ("Transparente", &[("BarOpacity", "0"), ("BarBlur", "false")]), ("Preta (OLED)", &[("BarColor", "#000000"), ("BarOpacity", "1"), ("BarBlur", "false")])],
        De::Inicio => &[("Padrão", &[]), ("Compacto", &[("StartColumns", "5"), ("StartHeight", "320"), ("StartIcon", "36"), ("StartSpacing", "48"), ("StartText", "11"), ("StartCorner", "14")]),
            ("Grande", &[("StartColumns", "8"), ("StartHeight", "640"), ("StartIcon", "64"), ("StartSpacing", "64"), ("StartText", "13"), ("StartCorner", "24")]), ("Só ícones", &[("StartColumns", "8"), ("StartHeight", "340"), ("StartNames", "false"), ("StartSpacing", "32")])],
    }
}
/// Muda so o visual; itens e comportamento ficam como estao.
fn aplicar_modelo(de: De, n: usize) { ajustes::zerar(match de { De::Dock => DOCK, De::Barra => BARRA, De::Inicio => INICIO }); for (c, v) in modelos(de)[n].1 { ajustes::mudar(c, ajustes::do_texto(v)); } }

// ---- As linhas de cada secao ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum F { Comeca, /** Um modulo abre com o Windows. */ Liga(&'static str), Abre(&'static str), Pastas, Area, Cenarios, Widget, Ajustes(&'static str), VerInicio, Modelo(De, usize), Zerar(De), Vidro, Icones, Pasta, Tirar(usize), Importar, Salvar, Programa, DoWindows }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Aba(usize), Busca, Limpa, Chave(&'static str), Escolha(&'static str, usize), Cor(&'static str, usize), Trilho(&'static str), Veloz(usize), Tecla(&'static str), Faz(F), Fechar, Min }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Un { Nada, Px, Cento, Ms }
enum C { Chave(&'static str), Liga(bool, F), Escolha(&'static str, &'static [(&'static str, &'static str)]), Veloz, Trilho(&'static str, f32, Un), Cor(&'static str), Tecla(&'static str), Botoes(Vec<(&'static str, F)>), Texto(&'static str) }
struct L { icone: &'static str, texto: String, c: C }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<L>), Botao(&'static str, F) }

fn pagina(aba: usize, s: &Sabe) -> Vec<Parte> {
    use Parte::*; use Un::*;
    let l = |icone, t: &str, c: C| L { icone, texto: t.into(), c };
    let c = |icone, t: &str, k: &'static str| L { icone, texto: t.into(), c: C::Chave(k) };
    let t = |icone, x: &str, k: &'static str, passo: f32, u: Un| L { icone, texto: x.into(), c: C::Trilho(k, passo, u) };
    let modelo = |de: De| Grupo(vec![L { icone: "brush", texto: "Aplicar".into(), c: C::Botoes(modelos(de).iter().enumerate().map(|(n, m)| (m.0, F::Modelo(de, n))).collect()) }]);
    match aba {
        0 => {
            let mut v = vec![Grupo(vec![l("power", "Iniciar com o Windows", C::Liga(s.comeca, F::Comeca)), l("contrast", "Aparência", C::Escolha("Theme", &[("Automática", "Auto"), ("Clara", "Light"), ("Escura", "Dark")])), c("fullscreen", "Sumir em jogos e vídeos em tela cheia", "HideInFullscreen")]),
                Titulo("Liquid Glass"), Grupo(vec![c("layers", "Usar vidro líquido na interface", "Glass")])];
            if ajustes::sim("Glass") {
                v.extend([Grupo(vec![t("palette", "Cor por cima", "GlassTint", 0.01, Cento), t("sun", "Desfoque", "GlassBlur", 1.0, Px), t("size", "Refração", "GlassDepth", 5.0, Nada), t("outline", "Largura da borda", "GlassBezel", 1.0, Px), t("contrast", "Separação de cores", "GlassDispersion", 0.01, Cento), l("restart", "Vidro de fábrica", C::Botoes(vec![("Restaurar", F::Vidro)]))]),
                    Titulo("Onde o vidro aparece"), Grupo(vec![c("dock", "Dock", "GlassDock"), c("menu", "Barra do topo", "GlassBar"), c("sliders", "Painéis (som, rede, central de ações…)", "GlassPanels"), c("search", "Busca", "GlassSearch"), c("start", "Menu iniciar", "GlassStart"), c("window", "Prévias das janelas", "GlassPreviews")])]);
            }
            v.extend([Titulo("Levar para outro computador"), Grupo(vec![l("sliders", "Ajustes, dock, iniciar e ícones", C::Botoes(vec![("Importar…", F::Importar), ("Salvar em arquivo…", F::Salvar)]))]),
                Titulo("Sobre"), Grupo(vec![l("info", "Versão", C::Texto(env!("CARGO_PKG_VERSION"))), l("folder", "Pasta dos ajustes", C::Botoes(vec![("Abrir", F::Programa)])), l("gear", "Configurações do Windows", C::Botoes(vec![("Abrir", F::DoWindows)]))])]);
            v
        }
        1 => {
            let com = |m: &'static str| L { icone: "power", texto: "Deixar pronto ao ligar o computador".into(), c: C::Liga(s.liga(m), F::Liga(m)) };
            vec![Titulo("MacFiles · Explorador de Arquivos"), Grupo(vec![l("folder", "Abrir pastas e discos no MacFiles", C::Liga(s.pastas, F::Pastas)), com("files"), l("open", "Janela do MacFiles", C::Botoes(vec![("Abrir", F::Abre("MacFiles"))]))]),
                Titulo("MacTask · Gerenciador de Tarefas"), Grupo(vec![com("task"), l("tasks", "Janela do MacTask", C::Botoes(vec![("Abrir", F::Abre("MacTask"))]))]),
                Titulo("MacDesk · Área de trabalho"), Grupo(vec![l("desktop", "Usar no lugar da área de trabalho do Windows", C::Liga(s.area, F::Area)), c("close", "Manter o Explorer do Windows fechado", "CloseExplorer"), c("info", "Mostrar os avisos dos programas na tela", "ToastBanners")]), Nota("Com ele fechado, os avisos e os atalhos do Windows ficam com o MacDesk. A lista está em Atalhos."),
                Titulo("MacTV · Cenários de telas"), Grupo(vec![c("sliders", "Mostrar os cenários na central de ações", "ShowScenes"), com("tv"), l("desktop", "Cenários", C::Botoes(vec![("Editar…", F::Cenarios)])), l("brush", "Widget da área de trabalho", C::Botoes(vec![("Personalizar…", F::Widget)]))]),
                Titulo("MacSnap · Capturas e gravações"), Grupo(vec![com("snap"), l("picture", "Janela do MacSnap", C::Botoes(vec![("Ajustes…", F::Ajustes("snap")), ("Abrir", F::Abre("MacSnap"))]))]),
                Titulo("MacView · Fotos e vídeos"), Grupo(vec![l("picture", "Janela do MacView", C::Botoes(vec![("Abrir", F::Abre("MacView"))]))])]
        }
        2 => vec![
            Grupo(vec![c("start", "Usar no lugar do menu Iniciar do Windows", "OwnStart"), l("align", "Posição", C::Escolha("StartPlace", &[("Esquerda", "Left"), ("Centro", "Center"), ("Direita", "Right"), ("Meio da tela", "Middle")]))]),
            Titulo("Conteúdo"), Grupo(vec![l("open", "Abrir mostrando", C::Escolha("StartPage", &[("Fixados", "Pinned"), ("Todos", "All")])), l("apps", "Todos os aplicativos", C::Escolha("StartList", &[("Grade", "Grid"), ("Por letra", "Letters"), ("Lista", "Rows")])), c("clock", "Arquivos recentes", "StartRecents"), t("sliders", "Quantos arquivos", "StartRecentCount", 1.0, Nada)]),
            Titulo("Rodapé"), Grupo(vec![c("tag", "Sua conta", "StartAccount"), c("open", "Pasta pessoal", "StartHome"), c("divider", "Documentos", "StartDocuments"), c("jump", "Downloads", "StartDownloads"), c("gear", "Configurações do Windows", "StartGear"), c("power", "Energia", "StartPower")]),
            Botao("Restaurar padrão do iniciar", F::Zerar(De::Inicio)),
        ],
        3 => vec![
            Titulo("Modelos prontos"), modelo(De::Inicio), Grupo(vec![l("window", "Ver como ficou", C::Botoes(vec![("Abrir o iniciar", F::VerInicio)]))]),
            Titulo("Tamanho"), Grupo(vec![t("apps", "Apps por linha", "StartColumns", 1.0, Nada), t("thickness", "Altura", "StartHeight", 10.0, Px), t("size", "Tamanho dos ícones", "StartIcon", 1.0, Px), t("spacing", "Espaço entre apps", "StartSpacing", 1.0, Px), c("tag", "Mostrar nomes", "StartNames"), t("tag", "Tamanho dos nomes", "StartText", 1.0, Px)]),
            Titulo("Fundo"), Grupo(vec![l("palette", "Cor", C::Cor("StartColor")), t("sun", "Opacidade (sem o vidro)", "StartOpacity", 0.01, Cento), t("corners", "Cantos arredondados", "StartCorner", 1.0, Px)]),
            Titulo("Animação"), Grupo(vec![l("speed", "Ao abrir", C::Escolha("StartFade", &[("Sem", "None"), ("Rápida", "Fast"), ("Suave", "Soft")]))]),
        ],
        4 => vec![
            Titulo("Modelos prontos"), modelo(De::Dock),
            Titulo("Tamanho e posição"), Grupo(vec![t("size", "Tamanho dos ícones", "IconSize", 1.0, Px), t("spacing", "Espaço entre ícones", "Spacing", 1.0, Nada), t("thickness", "Espessura", "Thickness", 1.0, Nada), t("ends", "Espaço nas pontas", "EndSpace", 1.0, Nada), t("edge", "Distância da borda", "EdgeGap", 1.0, Px), t("corners", "Cantos", "CornerRadius", 1.0, Nada), l("align", "Posição", C::Escolha("Alignment", &[("Esquerda", "Left"), ("Centro", "Center"), ("Direita", "Right")]))]),
            Titulo("Ampliação"), Grupo(vec![t("magnify", "Intensidade", "Magnification", 0.05, Cento), t("reach", "Alcance", "Reach", 10.0, Nada)]),
        ],
        5 => vec![
            Titulo("Fundo"), Grupo(vec![l("palette", "Cor", C::Cor("ShelfColor")), t("sun", "Opacidade", "ShelfOpacity", 0.01, Cento), c("layers", "Desfoque (vidro)", "Blur"), c("outline", "Contorno", "ShowShelfBorder")]),
            Titulo("Indicador de app aberto"), Grupo(vec![l("indicator", "Estilo", C::Escolha("Indicator", &[("Ponto", "Dot"), ("Traço", "Line"), ("Um por janela", "PerWindow"), ("Nenhum", "None")])), l("palette", "Cor", C::Cor("IndicatorColor"))]),
            Titulo("Ícones"), Grupo(vec![c("apps", "Usar o pack de ícones personalizado", "IconPack"), l("picture", "Ícone de cada programa", C::Botoes(vec![("Ícones dos programas…", F::Icones)])), c("plate", "Fundo padronizado atrás dos ícones", "IconPlate"), c("moon", "Apagar ícones de apps fechados", "DimClosed")]),
        ],
        6 => {
            let mut pastas = vec![l("folder", "Pastas na dock", C::Botoes(vec![("Adicionar Pasta…", F::Pasta)]))];
            pastas.extend(s.pontas.iter().enumerate().map(|(n, p)| l("folder", p, C::Botoes(vec![("Tirar", F::Tirar(n))]))));
            vec![
                Titulo("Itens"), Grupo(vec![c("start", "Botão Iniciar", "ShowStart"), c("trash", "Lixeira", "ShowTrash"), c("apps", "Apps abertos que não estão fixados", "ShowRunning"), c("divider", "Divisórias", "ShowDivider"), c("tag", "Nome ao passar o mouse", "ShowNames"), c("badge", "Número de avisos no ícone", "ShowBadges"), c("desktop", "Dock também nos outros monitores", "DockEverywhere")]), Grupo(pastas),
                Titulo("Prévia das janelas"), Grupo(vec![c("window", "Mostrar ao parar o mouse em um app aberto", "WindowPreviews"), t("timer", "Espera para mostrar", "PreviewDelay", 50.0, Ms), c("magnify", "Ampliar ao parar o mouse em uma tela", "WindowPeek"), t("timer", "Espera para ampliar", "PeekDelay", 50.0, Ms)]),
                Titulo("Animação das janelas"), Grupo(vec![c("minimize", "Efeito gênio", "Genie"), l("speed", "Velocidade", C::Veloz), t("timer", "Abrir e restaurar", GENIOS[0], 20.0, Ms), t("timer", "Minimizar", GENIOS[1], 20.0, Ms), t("timer", "Fechar", GENIOS[2], 20.0, Ms)]),
                Titulo("Esconder"), Grupo(vec![l("hide", "Quando", C::Escolha("DockHiding", &[("Se encostar", "Smart"), ("Sempre", "Always"), ("Nunca", "Never")])), c("start", "Aparecer junto com o menu Iniciar", "ShowWithStart"), t("timer", "Espera para esconder", "HideDelay", 100.0, Ms), t("speed", "Duração do movimento", "SlideTime", 20.0, Ms)]),
                Titulo("Cliques"), Grupo(vec![l("cursor", "Clicar no app em uso", C::Escolha("ClickActive", &[("Minimiza", "Minimize"), ("Alterna janelas", "Cycle"), ("Nada", "Nothing")])), c("mouse", "Botão do meio abre nova janela", "MiddleClickOpens"), c("jump", "Ícone pula ao abrir", "Bounce"), c("lock", "Travar ordem dos ícones", "LockDock")]),
                Botao("Restaurar padrão da dock", F::Zerar(De::Dock)),
            ]
        }
        7 => vec![
            Grupo(vec![c("hide", "Recolher a barra (protege telas OLED)", "HideBar"), c("window", "Juntar com os menus do Photoshop", "MergeAppMenus")]), Nota("Recolhida, ela some por inteiro. Encoste o mouse no topo da tela para ela descer."),
            Titulo("Lado esquerdo"), Grupo(vec![c("start", "Botão do Windows", "BarSystem"), c("apps", "Nome do app em uso", "BarAppName"), c("menu", "Menu Janela", "BarWindowMenu")]),
            Titulo("Relógio"), Grupo(vec![l("clock", "Data", C::Escolha("BarDate", &[("Completa", "Full"), ("Curta", "Short"), ("Nenhuma", "None")])), c("sun", "Formato de 12 horas", "Clock12"), c("timer", "Segundos", "ShowSeconds")]),
            Titulo("Tocando agora"), Grupo(vec![c("music", "Controles de música", "BarMedia"), c("cursor", "Abrir o painel ao passar o mouse", "MediaHover"), c("tag", "Título da música", "ShowMediaTitle"), t("align", "Máximo de letras", "MediaChars", 1.0, Nada)]),
            Titulo("Também na ilha"), Grupo(vec![c("info", "Avisos de volume, bateria e fones", "IslandNotices"), c("mic", "Programa que usa o microfone", "IslandMic")]),
            Titulo("Lado direito"), Grupo(vec![c("tray", "Ícones da bandeja", "ShowTray"), c("battery", "Bateria", "BarBattery"), c("volume", "Volume", "BarVolume"), c("bluetooth", "Bluetooth", "ShowBluetooth"), c("wifi", "Rede", "BarNetwork"), c("search", "Busca", "ShowSearch"), c("sliders", "Central de ações", "ShowControlCenter")]),
            Botao("Restaurar padrão da barra", F::Zerar(De::Barra)),
        ],
        8 => vec![
            Titulo("Modelos prontos"), modelo(De::Barra),
            Titulo("Tamanho"), Grupo(vec![t("thickness", "Altura", "BarHeight", 1.0, Px), t("size", "Tamanho dos ícones e textos", "BarScale", 0.05, Cento), t("spacing", "Espaço entre itens", "BarSpacing", 1.0, Nada), t("ends", "Espaço nas pontas", "BarEnds", 1.0, Nada)]),
            Titulo("Fundo"), Grupo(vec![l("palette", "Cor", C::Cor("BarColor")), t("sun", "Opacidade", "BarOpacity", 0.01, Cento), c("layers", "Desfoque (vidro)", "BarBlur"), c("outline", "Linha embaixo", "BarLine")]),
            Titulo("Textos e ícones"), Grupo(vec![l("palette", "Cor", C::Cor("BarInk"))]),
        ],
        _ => {
            let k = |icone, x: &str, t: &'static str| L { icone, texto: x.into(), c: C::Texto(t) };
            let mut mouse = vec![k("volume", "Mudar o volume, sobre o ícone dele", "Roda do mouse"), k("clock", "Mudar o mês do calendário", "Roda do mouse"), k("gear", "Ver o menu da barra ou da dock", "Botão direito")];
            if ajustes::sim("MiddleClickOpens") { mouse.push(k("window", "Abrir outra janela do programa, na dock", "Botão do meio")); }
            vec![
                Titulo("Em qualquer lugar"), Grupo(vec![k("start", "Abrir o menu iniciar", "Windows ou Ctrl+Esc"), l("search", "Atalho da busca", C::Tecla("SearchHotkey")), l("mission", "Atalho do Mission Control", C::Tecla("MissionHotkey")), k("dock", "Mostrar ou esconder a barra do Windows", "Ctrl+Alt+B")]),
                Nota("Para trocar os da busca e do Mission Control, clique neles e aperte as teclas. Backspace deixa sem atalho."),
                Titulo("Com o Explorer fechado"), Grupo(vec![k("window", "Trocar de janela", "Alt+Tab"), k("close", "Fechar a janela marcada no Alt+Tab", "Q, W ou Delete"), k("mission", "Mission Control", "Win+Tab"), k("folder", "Abrir o MacFiles", "Win+E"), k("desktop", "Mostrar a área de trabalho", "Win+D"), k("hide", "Minimizar tudo e trazer de volta", "Win+M e Win+Shift+M"), k("window", "Encaixar a janela na tela", "Win+Setas"), k("window", "Levar a janela para a outra tela", "Win+Shift+← e →"), k("menu", "Colar algo copiado antes", "Win+V"), k("badge", "Emojis e símbolos", "Win+."), k("tasks", "Ferramentas do sistema", "Win+X"), k("search", "Buscar", "Win+S"), k("sliders", "Central de ações", "Win+A"), k("info", "Avisos e calendário", "Win+N"), k("dock", "Abrir um programa da dock", "Win+1 a Win+9"), k("outline", "Capturar um pedaço da tela", "Win+Shift+S"), k("gear", "Configurações do Windows", "Win+I")]),
                Nota("Com o Explorer aberto, quem cuida destes é o Windows."),
                Titulo("Na busca"), Grupo(vec![k("cursor", "Escolher um resultado", "↑ e ↓"), k("open", "Abrir o escolhido", "Enter"), k("folder", "Mostrar o arquivo na pasta", "Ctrl+Enter"), k("menu", "Ver mais opções", "Menu"), k("hide", "Limpar o texto ou fechar", "Esc")]),
                Titulo("No menu iniciar"), Grupo(vec![k("cursor", "Escolher um programa", "Setas"), k("open", "Abrir o escolhido", "Enter"), k("apps", "Trocar entre fixados e todos", "Tab"), k("hide", "Voltar ou fechar", "Esc")]),
                Titulo("No Mission Control"), Grupo(vec![k("cursor", "Escolher uma janela", "Setas ou Tab"), k("open", "Ir para a janela escolhida", "Enter ou Espaço"), k("close", "Fechar uma janela", "Botão do meio"), k("hide", "Voltar sem escolher", "Esc")]),
                Titulo("Com o mouse"), Grupo(mouse),
                Titulo("Nos ajustes"), Grupo(vec![k("search", "Buscar opção", "Ctrl+F")]),
            ]
        }
    }
}
/// As linhas que tem todas as palavras, no nome delas ou no do grupo e da secao.
fn achar(texto: &str, s: &Sabe) -> Vec<(usize, Vec<L>)> {
    let busca = nomes::simples(texto);
    let p: Vec<&str> = busca.split_whitespace().collect();
    (0..ABAS.len()).filter_map(|a| {
        let (mut v, mut grupo) = (vec![], "");
        for parte in pagina(a, s) { match parte {
            Parte::Titulo(t) => grupo = t,
            Parte::Grupo(g) => v.extend(g.into_iter().filter(|l| { let n = nomes::simples(&format!("{} {grupo} {}", l.texto, ABAS[a].0)); p.iter().all(|p| n.contains(p)) }).map(|mut l| { if ["Cor", "Altura", "Opacidade", "Estilo", "Quando", "Aplicar", "Posição"].contains(&l.texto.as_str()) && !grupo.is_empty() { l.texto = format!("{grupo}: {}", l.texto.to_lowercase()); } l })),
            _ => {}
        } }
        (!v.is_empty()).then_some((a, v))
    }).collect()
}

// ---- A janela ----

/// O que se pergunta ao Windows uma vez, e nao a cada desenho.
#[derive(Default)]
struct Sabe { comeca: bool, ligados: Vec<&'static str>, pastas: bool, area: bool, pontas: Vec<String> }
impl Sabe {
    fn ler() -> Sabe { Sabe { comeca: casa::ligado("bar"), ligados: ["files", "task", "tv", "snap"].into_iter().filter(|m| casa::ligado(m)).collect(), pastas: crate::files::ligacao::ligada(), area: crate::ajustes::Ajustes::abrir().ligada, pontas: ajustes::pastas().iter().filter_map(|p| Some(super::programas::nome(p.em("Path")?.txt()?))).collect() } }
    fn liga(&self, m: &str) -> bool { self.ligados.contains(&m) }
}
struct Opcoes { aba: usize, rolou: f32, sobra: f32, bot: Botoes<Ac>, puxa: Option<(&'static str, f32, Area)>, s: Sabe, busca: Campo, escreve: bool, aceso: bool, ouvindo: Option<&'static str>, recado: Option<(&'static str, String)>, aviso: Option<String>, pend: u8 }
thread_local! { static ABERTA: Cell<isize> = const { Cell::new(0) }; static ABA: Cell<usize> = const { Cell::new(0) }; }
const IR: usize = 1; const GRAVAR: usize = 2; const VALER: usize = 3; const PISCA: usize = 4; const RELER: usize = 5; const AVISO: usize = 6;
const P_DOCK: u8 = 1; const P_BARRA: u8 = 2; const P_TEMA: u8 = 4; const P_TECLA: u8 = 8;
fn quem(c: &str) -> u8 {
    match c {
        "Theme" | "HideInFullscreen" => P_DOCK | P_BARRA | P_TEMA,
        "OwnStart" => P_TECLA,
        c if c.starts_with("Glass") => P_DOCK | P_BARRA,
        c if c.starts_with("Start") || c.starts_with("Genie") => 0,
        c if BARRA.contains(&c) || BARRA_RESTO.contains(&c) => P_BARRA,
        _ => P_DOCK,
    }
}
thread_local! { static RECADO: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }
/// Uma frase na janela, se ela estiver aberta.
pub fn avisar(t: String) { let j = Jan(ABERTA.get()); if j.viva() { RECADO.set(Some(t)); j.avisar(AVISO); } }
pub fn reler() { let j = Jan(ABERTA.get()); if j.viva() { j.avisar(RELER); } }
/// Uma janela so: pedir de novo traz a que esta aberta.
pub fn abrir(aba: Option<usize>) {
    let j = Jan(ABERTA.get());
    if j.viva() { if let Some(a) = aba { ABA.set(a); j.avisar(IR); } unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } let _ = SetForegroundWindow(j.h()); } return; }
    let m = tomada::sob_o_mouse();
    let (l, a) = (((LARGO * m.k) as i32).min(larg(m.livre)), ((ALTO * m.k) as i32).min(alt(m.livre)));
    let (x, y) = (m.livre.left + (larg(m.livre) - l) / 2, m.livre.top + (alt(m.livre) - a) / 2);
    if let Ok(j) = crate::snap::peca::abrir(Molde { titulo: "Ajustes do MacBar".into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, comum: true, fixa: true, modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, Opcoes::nova(aba.unwrap_or(ABA.get()))) { ABERTA.set(j.0); j.mostrar(true); }
}
/// Abre no MacFiles uma janela de escolher por cima desta, e a resposta volta para ca.
pub fn perguntar(j: Jan, e: impl FnOnce() -> Escolha + Send + 'static, f: impl FnOnce(String) + Send + 'static) {
    let (r, k, n) = (j.lugar(), j.k(), j.0);
    crate::files::perguntar(n, r, k, e, move |v| { if let Some(c) = v.into_iter().next() { super::entregar(Box::new(move || f(c))); } });
}
pub fn por_pasta(c: String) {
    let c = c.trim_end_matches('\\').to_string();
    let mut v = ajustes::pastas();
    if c.len() < 3 || v.iter().any(|p| p.em("Path").and_then(|p| p.txt()).is_some_and(|p| p.eq_ignore_ascii_case(&c))) { return; }
    v.push(J::Obj(vec![("Path".into(), J::Txt(c)), ("View".into(), J::Txt("Auto".into())), ("Sort".into(), J::Txt("Name".into()))]));
    ajustes::por_pastas(v);
    dock::acertar(); reler();
}
fn importar(c: String) {
    crate::casco::em_outra_linha(move || { let r = copia::ler(&c); super::entregar(Box::new(move || match r {
        Err(e) => avisar(format!("Não deu para importar: {e}")),
        Ok(p) => {
            let mut t = "Trocar os ajustes, a dock e o iniciar pelos do arquivo?".to_string();
            if p.faltam > 0 { t += &format!(" Programas que não estão aqui e ficam de fora: {}.", p.faltam); }
            if !modal(|| unsafe { crate::menu::confirmar(desenhos::de("sliders"), &t, "Trocar", "Cancelar", 60) }) { return; }
            match copia::aplicar(&p) { Ok(()) => { recarregar(); avisar("Pronto. Os de antes ficaram na pasta antes-de-importar.".into()); } Err(e) => avisar(format!("Não deu para importar: {e}")) }
        }
    })); });
}
/// Os arquivos mudaram por inteiro.
fn recarregar() { ajustes::abrir(); nomes::esquecer(); super::iniciar::esquecer_icones(); dock::acertar(); topo::acertar(); tecla::religar(); reler(); }

impl Opcoes {
    fn nova(aba: usize) -> Opcoes { Opcoes { aba, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, s: Sabe::ler(), busca: Campo::default(), escreve: false, aceso: true, ouvindo: None, recado: None, aviso: None, pend: 0 } }
    fn mudou(&mut self, j: Jan, c: &str) { self.valer(j, quem(c)); }
    fn valer(&mut self, j: Jan, p: u8) { if self.pend == 0 && p != 0 { j.tempo(VALER, 30); } self.pend |= p; j.tempo(GRAVAR, 400); }
    fn arrastar(&mut self, j: Jan, x: f32) {
        let Some((c, passo, a)) = self.puxa else { return };
        let (de, ate) = ajustes::limites(c);
        let v = passar(de + parte_em(a, x) * (ate - de), passo).clamp(de, ate);
        if (v - ajustes::num(c)).abs() > passo / 4.0 { ajustes::mudar(c, J::Num((v as f64 * 100.0).round() / 100.0)); self.mudou(j, c); }
    }
    fn fazer(&mut self, j: Jan, a: Ac) {
        match a {
            Ac::Aba(n) => { (self.aba, self.rolou) = (n, 0.0); ABA.set(n); self.busca.por(""); self.escreve = false; }
            Ac::Limpa => { self.busca.por(""); self.rolou = 0.0; }
            Ac::Chave(c) => { ajustes::mudar(c, J::Sim(!ajustes::sim(c))); self.mudou(j, c); }
            Ac::Escolha(c, n) => if let Some(v) = opcoes_de(c).and_then(|o| o.get(n)) { ajustes::mudar(c, J::Txt(v.1.into())); self.mudou(j, c); },
            Ac::Cor(c, n) => { ajustes::mudar(c, J::Txt(valor_da_cor(c, n))); self.mudou(j, c); }
            Ac::Veloz(n) => { for g in GENIOS { ajustes::mudar(g, J::Num(VELOZ[n].1 as f64)); } self.valer(j, 0); }
            Ac::Tecla(c) => { self.ouvindo = Some(c); self.recado = None; tecla::desligar(); }
            Ac::Fechar => j.fechar(),
            Ac::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            Ac::Faz(f) => self.faz(j, f),
            Ac::Busca | Ac::Trilho(_) => {}
        }
    }
    fn faz(&mut self, j: Jan, f: F) {
        match f {
            F::Comeca => { casa::ligar("bar", !self.s.comeca); self.s = Sabe::ler(); }
            F::Liga(m) => { casa::ligar(m, !self.s.liga(m)); self.s = Sabe::ler(); }
            F::Pastas => { crate::files::ligacao::ligar(!self.s.pastas); self.s = Sabe::ler(); }
            F::Area => { casa::pedir(Pedido::Area(if self.s.area { crate::janela::Pedido::Desligar } else { crate::janela::Pedido::Ligar })); self.s.area = !self.s.area; }
            F::Abre(m) => if m == "MacFiles" { casa::pedir_pasta(""); } else { casa::mostrar_modulo(m); },
            F::Ajustes(_) => casa::pedir(Pedido::Snap(crate::Snap::Ajustes)),
            F::Cenarios => casa::pedir_tv(crate::tv::janela::Pedido::Cenarios),
            F::Widget => casa::pedir_tv(crate::tv::janela::Pedido::Widget),
            F::VerInicio => { ajustes::guardar(); adiar(|| if !iniciar::aberto() { iniciar::alternar(true); }); }
            F::Modelo(d, n) => { aplicar_modelo(d, n); self.valer(j, P_DOCK | P_BARRA); }
            F::Zerar(d) => {
                let (a, b, t) = match d { De::Dock => (DOCK, DOCK_RESTO, "Voltar a dock ao padrão?"), De::Barra => (BARRA, BARRA_RESTO, "Voltar a barra ao padrão?"), De::Inicio => (INICIO, INICIO_RESTO, "Voltar o iniciar ao padrão?") };
                adiar(move || if modal(|| unsafe { crate::menu::confirmar(desenhos::de("restart"), t, "Restaurar", "Cancelar", 60) }) { ajustes::zerar(a); ajustes::zerar(b); ajustes::guardar(); dock::acertar(); topo::acertar(); reler(); });
            }
            F::Vidro => { ajustes::zerar(VIDRO); self.valer(j, P_DOCK | P_BARRA); }
            F::Icones => adiar(|| trocar::abrir(None)),
            F::Pasta => adiar(move || perguntar(j, || Escolha::de_pasta("Escolha uma pasta para a dock", "Adicionar"), por_pasta)),
            F::Tirar(n) => { let mut v = ajustes::pastas(); if n < v.len() { v.remove(n); ajustes::por_pastas(v); self.s = Sabe::ler(); self.valer(j, P_DOCK); } }
            F::Importar => adiar(move || perguntar(j, || Escolha::de_arquivo("Importar ajustes", "Importar", "Ajustes do MacBar (*.macbar)", &["*.macbar"]), importar)),
            F::Salvar => adiar(move || perguntar(j, || Escolha::para_salvar("Salvar ajustes", "MacBar.macbar", "Ajustes do MacBar (*.macbar)", &["*.macbar"]), |c| {
                let c = if c.to_lowercase().ends_with(".macbar") { c } else { c + ".macbar" };
                ajustes::guardar();
                avisar(match copia::salvar(&c) { Ok(()) => format!("Salvo em {c}"), Err(e) => format!("Não deu para salvar: {e}") });
            })),
            F::Programa => casa::pedir_pasta(&ajustes::pasta().display().to_string()),
            F::DoWindows => crate::casco::abrir("ms-settings:"),
        }
    }
    fn parar_de_ouvir(&mut self) { if self.ouvindo.take().is_some() { tecla::religar(); } }
    fn ouvir(&mut self, j: Jan, k: VIRTUAL_KEY) {
        let Some(c) = self.ouvindo else { return };
        if matches!(k, VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_LWIN | VK_RWIN) { return; }
        let (ctrl, shift, a) = teclas();
        let m = a as u32 | (ctrl as u32) << 1 | (shift as u32) << 2 | ((apertada(VK_LWIN) || apertada(VK_RWIN)) as u32) << 3;
        if m == 0 && k == VK_ESCAPE { self.recado = None; return self.parar_de_ouvir(); }
        let novo = if m == 0 && k == VK_BACK { "0,0".to_string() } else { format!("{m},{}", k.0) };
        if novo != "0,0" && novo != ajustes::txt(c) {
            if !tecla::segura(&novo) { self.recado = Some((c, "Junte com Ctrl, Alt ou Win".into())); return; }
            let outra = if c == "SearchHotkey" { "MissionHotkey" } else { "SearchHotkey" };
            if novo == ajustes::txt(outra) || !tecla::livre(&novo) { self.recado = Some((c, format!("{} já está em uso. Tente outro", tecla::nome(&novo)))); return; }
        }
        ajustes::mudar(c, J::Txt(novo)); self.valer(j, 0); self.recado = None; self.parar_de_ouvir();
    }
    fn controle(&mut self, d: &Tela, t: &Tema, c: C, dir: f32, meio: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        let s = self.bot.sobre;
        let botao = |v: &mut Vec<(Area, Ac, &'static str)>, dir: f32, n: &str, a: Ac, aceso: bool| { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); if aceso { d.contorno(q, 8.0, t.destaque, 1.5); } d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); q.x - 8.0 };
        let liga = |v: &mut Vec<(Area, Ac, &'static str)>, sim, a| { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, sim); v.push((q.folga(4.0), a, "")); };
        match c {
            C::Chave(c) => liga(v, ajustes::sim(c), Ac::Chave(c)),
            C::Liga(sim, f) => liga(v, sim, Ac::Faz(f)),
            C::Escolha(c, o) => { let n: Vec<&str> = o.iter().map(|o| o.0).collect(); let q = ajustes::txt(c); let em = if let Some(Ac::Escolha(k, i)) = s { (k == c).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, o.iter().position(|o| o.1 == q), em).into_iter().enumerate() { v.push((a, Ac::Escolha(c, i), "")); } }
            C::Veloz => { let q = VELOZ.iter().position(|x| GENIOS.iter().all(|g| ajustes::num(g) == x.1)); let em = if let Some(Ac::Veloz(i)) = s { Some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &VELOZ.map(|x| x.0), q, em).into_iter().enumerate() { v.push((a, Ac::Veloz(i), "")); } }
            C::Trilho(c, _, u) => {
                let (x, (de, ate)) = (ajustes::num(c), ajustes::limites(c));
                let n = match u { Un::Nada => format!("{x:.0}"), Un::Px => format!("{x:.0} px"), Un::Cento => format!("{:.0}%", x * 100.0), Un::Ms => format!("{x:.0} ms") };
                d.texto(&n, area(dir - 60.0, meio - 14.0, 60.0, 28.0), 12.0, false, Lado::Dir, t.fraco);
                let q = area(dir - 264.0, meio - 12.0, 198.0, 24.0);
                trilho(d, t, q, (x - de) / (ate - de)); v.push((q, Ac::Trilho(c), ""));
            }
            C::Cor(c) => {
                let a = ajustes::txt(c);
                for (n, (nome, cor)) in CORES.iter().enumerate().skip(1) { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if a.eq_ignore_ascii_case(&valor_da_cor(c, n)) { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(*cor)), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(c, n), nome)); }
                botao(v, dir - (CORES.len() - 1) as f32 * 30.0 - 8.0, "Auto", Ac::Cor(c, 0), !a.starts_with('#'));
            }
            C::Tecla(c) => {
                let recado = self.recado.as_ref().filter(|r| r.0 == c).map(|r| r.1.clone());
                let nome = Some(tecla::nome(&ajustes::txt(c))).filter(|n| !n.is_empty()).unwrap_or("Nenhum".into());
                botao(v, dir, &recado.unwrap_or(if self.ouvindo == Some(c) { "Aperte o atalho…".into() } else { nome }), Ac::Tecla(c), self.ouvindo == Some(c));
            }
            C::Botoes(b) => { let mut x = dir; for (n, f) in b.into_iter().rev() { x = botao(v, x, n, Ac::Faz(f), false); } }
            C::Texto(n) => d.texto(n, area(dir - 260.0, meio - 14.0, 260.0, 28.0), 13.0, false, Lado::Dir, t.fraco),
        }
    }
    fn grupo(&mut self, d: &Tela, t: &Tema, g: Vec<L>, a: Area, v: &mut Vec<(Area, Ac, &'static str)>) {
        d.cartao(a, t);
        for (n, l) in g.into_iter().enumerate() {
            let y = a.y + 2.0 + n as f32 * LINHA;
            if n > 0 { d.linha(a.x + 46.0, y, a.w - 60.0, t.sobre); }
            d.colorido(desenhos::de(l.icone), area(a.x + 14.0, y + 9.0, 20.0, 20.0));
            d.texto(&l.texto, area(a.x + 46.0, y, a.w - 60.0, LINHA), 13.0, false, Lado::Esq, t.texto);
            self.controle(d, t, l.c, a.x + a.w - 14.0, y + LINHA / 2.0, v);
        }
    }
    fn escrever(&mut self, j: Jan, sim: bool) { self.escreve = sim; self.aceso = true; if sim { self.busca.todo(); j.tempo(PISCA, 530); } else { j.parar(PISCA); } }
}
/// Ao passo mais perto.
fn passar(v: f32, passo: f32) -> f32 { (v / passo).round() * passo }
/// As opcoes de um ajuste, da propria tabela das secoes.
fn opcoes_de(c: &str) -> Option<&'static [(&'static str, &'static str)]> { (0..ABAS.len()).flat_map(|a| pagina(a, &Sabe::default())).find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let C::Escolha(k, o) = l.c { (k == c).then_some(o) } else { None }) } else { None }) }
fn passo_de(c: &str) -> f32 { (0..ABAS.len()).flat_map(|a| pagina_toda(a)).find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let C::Trilho(k, p, _) = l.c { (k == c).then_some(p) } else { None }) } else { None }).unwrap_or(1.0) }
fn pagina_toda(a: usize) -> Vec<Parte> { pagina(a, &Sabe::default()) }

impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = ajustes::tema();
        let mut v = vec![];
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        let (x, dir) = (LADO + 24.0, w - 22.0);
        let mut y = TOPO - self.rolou;
        let texto = self.busca.texto();
        let buscando = !texto.trim().is_empty();
        d.cortar(area(LADO, TOPO - 4.0, w - LADO, h - TOPO + 4.0), || {
            let titulo = |y: &mut f32, s: &str| { d.texto(s, area(x + 15.0, *y, 500.0, 18.0), 12.0, true, Lado::Esq, t.fraco); *y += 24.0; };
            if buscando {
                let v2 = achar(&texto, &self.s);
                if v2.is_empty() { d.texto("Nenhuma opção encontrada", area(x, TOPO, dir - x, 80.0), 13.0, false, Lado::Meio, t.fraco); }
                for (n, g) in v2 { titulo(&mut y, ABAS[n].0); let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0); self.grupo(d, &t, g, a, &mut v); y += a.h + 16.0; }
                return;
            }
            for p in pagina(self.aba, &self.s) { match p {
                Parte::Titulo(s) => titulo(&mut y, s),
                Parte::Nota(s) => { y -= 8.0; for l in crate::snap::opcoes::linhas(d, s, dir - x - 30.0, 12.0) { d.texto(&l, area(x + 15.0, y, dir - x - 26.0, 16.0), 12.0, false, Lado::Esq, t.fraco); y += 16.0; } y += 16.0; }
                Parte::Grupo(g) => { let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0); self.grupo(d, &t, g, a, &mut v); y += a.h + 16.0; }
                Parte::Botao(n, f) => { let l = d.medida(n, 13.0, false).ceil() + 32.0; let q = area(x, y, l, 30.0); pilula(d, &t, q, n, None, self.bot.sobre == Some(Ac::Faz(f)), true); v.push((q, Ac::Faz(f), "")); y += 46.0; }
            } }
        });
        self.sobra = (y + self.rolou - h + 6.0).max(0.0);
        self.rolou = self.rolou.min(self.sobra);
        // O que rolou para fora nao recebe o clique.
        v.retain(|b| b.0.y + b.0.h > TOPO - 4.0);
        if self.sobra > 0.0 { let m = h - TOPO; let l = m * m / (m + self.sobra); d.cheio(area(w - 8.0, TOPO + (m - l) * self.rolou / self.sobra, 5.0, l), 2.5, t.trilho); }
        d.texto(if buscando { "Resultados" } else { ABAS[self.aba].0 }, area(x + 2.0, 12.0, 300.0, 34.0), 21.0, true, Lado::Esq, t.texto);
        d.cheio(area(0.0, 0.0, LADO, h), 0.0, t.lado);
        d.cheio(area(LADO - 1.0, 0.0, 1.0, h), 0.0, t.sobre);
        d.texto("MacBar", area(18.0, 8.0, 140.0, 30.0), 13.0, true, Lado::Esq, t.fraco);
        let q = area(12.0, 42.0, LADO - 25.0, 30.0);
        d.cheio(q, 8.0, t.sobre);
        if self.escreve { d.contorno(q, 8.0, t.destaque, 1.5); }
        d.simbolo("\u{E721}", area(q.x + 6.0, q.y, 22.0, q.h), 12.0, t.fraco);
        if self.busca.vazio() && !self.escreve { d.texto("Buscar opção", area(q.x + 32.0, q.y, q.w - 40.0, q.h), 12.5, false, Lado::Esq, t.fraco); }
        self.busca.pintar(d, &t, area(q.x + 32.0, q.y, q.w - 58.0, q.h), 12.5, self.escreve, self.aceso, false);
        v.push((q, Ac::Busca, ""));
        if !self.busca.vazio() { let b = area(q.x + q.w - 26.0, q.y + 3.0, 24.0, 24.0); d.simbolo("\u{E8BB}", b, 8.0, if self.bot.sobre == Some(Ac::Limpa) { t.texto } else { t.fraco }); v.push((b, Ac::Limpa, "Limpar")); }
        for (n, (s, i)) in ABAS.into_iter().enumerate() {
            let q = area(8.0, 84.0 + n as f32 * 38.0, LADO - 17.0, 36.0);
            if n == self.aba && !buscando { d.cheio(q, 9.0, t.aberto); } else if self.bot.sobre == Some(Ac::Aba(n)) { d.cheio(q, 9.0, t.cartao); }
            d.colorido(desenhos::de(i), area(q.x + 10.0, q.y + 8.0, 20.0, 20.0));
            d.texto(s, area(q.x + 40.0, q.y, 150.0, 36.0), 13.0, false, Lado::Esq, t.texto);
            v.push((q, Ac::Aba(n), ""));
        }
        if let Some(a) = &self.aviso { let l = (d.medida(a, 12.5, false).ceil() + 32.0).min(w - LADO - 40.0); let q = area(LADO + (w - LADO - l) / 2.0, h - 48.0, l, 34.0); d.cheio(q, 10.0, t.menu); d.contorno(q, 10.0, t.borda, 1.0); d.texto(a, area(q.x + 14.0, q.y, q.w - 28.0, q.h), 12.5, false, Lado::Meio, t.texto); }
        for (n, (s, a, nome)) in [("\u{E921}", Ac::Min, "Minimizar"), ("\u{E8BB}", Ac::Fechar, "Fechar")].into_iter().enumerate() {
            let q = area(w - 92.0 + n as f32 * 46.0, 0.0, 46.0, 32.0);
            let em = self.bot.sobre == Some(a);
            if em { d.cheio(q, 0.0, if a == Ac::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, q, 10.0, if em && a == Ac::Fechar { tinta(0xFFFFFFFF) } else { t.texto });
            v.push((q, a, nome));
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(IR) => { let a = ABA.get(); self.fazer(j, Ac::Aba(a)); }
            E::Tempo(RELER) => self.s = Sabe::ler(),
            E::Tempo(AVISO) => if let Some(t) = RECADO.take() { self.aviso = Some(t); j.tempo(AVISO, 7000); } else { j.parar(AVISO); self.aviso = None; },
            E::Tempo(GRAVAR) => { j.parar(GRAVAR); ajustes::guardar(); return true; }
            E::Tempo(VALER) => {
                j.parar(VALER);
                let p = std::mem::take(&mut self.pend);
                adiar(move || { if p & P_DOCK != 0 { dock::acertar(); } if p & P_BARRA != 0 { topo::acertar(); } if p & P_TECLA != 0 { tecla::religar(); } if p & P_TEMA != 0 { unsafe { let _ = SendMessageW(j.h(), WM_SETTINGCHANGE, None, None); } } });
                return true;
            }
            E::Tempo(PISCA) => { if !self.escreve { j.parar(PISCA); } self.aceso = !self.aceso; }
            E::Move(x, _) if self.busca.puxar(x) => {}
            E::Move(x, y) => if self.puxa.is_some() { self.arrastar(j, x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, dupla) => {
                if self.ouvindo.is_some() { self.recado = None; self.parar_de_ouvir(); }
                match self.bot.descer(x, y) {
                    Some(Ac::Busca) => { if !self.escreve { self.escrever(j, true); } self.busca.apertar(x, dupla, teclas().1); }
                    b => { if self.escreve { self.escrever(j, false); } if let Some(Ac::Trilho(c)) = b { self.puxa = self.bot.onde(Ac::Trilho(c)).map(|a| (c, passo_de(c), a)); self.bot.preso = None; self.arrastar(j, x); } }
                }
            }
            E::Sobe(x, y) => { self.busca.soltar(); if self.puxa.take().is_none() { if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); } } }
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(k) if self.ouvindo.is_some() => self.ouvir(j, k),
            E::Letra(_) if self.ouvindo.is_some() => {}
            E::Tecla(VK_F) if teclas().0 => self.escrever(j, true),
            E::Tecla(k) if self.escreve => { let (c, s, _) = teclas(); self.aceso = true; match self.busca.tecla(k, c, s) { Fez::Esc => { if self.busca.vazio() { self.escrever(j, false); } self.busca.por(""); self.rolou = 0.0; } Fez::Mudou => self.rolou = 0.0, _ => {} } }
            E::Letra(c) if self.escreve => { self.busca.letra(c); self.aceso = true; self.rolou = 0.0; }
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Tecla(k @ (VK_UP | VK_DOWN)) => { let n = (self.aba + if k == VK_UP { ABAS.len() - 1 } else { 1 }) % ABAS.len(); self.fazer(j, Ac::Aba(n)); }
            E::Foco(true) => self.s = Sabe::ler(),
            E::Foco(false) => { self.recado = None; self.parar_de_ouvir(); }
            E::Medida | E::Tema => {}
            E::Cru(WM_DESTROY, ..) => { self.parar_de_ouvir(); ajustes::guardar(); ABERTA.set(0); return true; }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.puxa.is_none() && y < 40.0 && self.bot.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
    fn cursor(&self) -> PCWSTR { match self.bot.sobre { Some(Ac::Busca) => IDC_IBEAM, Some(_) => IDC_HAND, None => IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}
pub fn fotos(destino: &str, k: f32, tom: &str) -> windows::core::Result<()> {
    for n in 0..ABAS.len() { foto(&format!("{destino}\\opcoes-{n}-{tom}.bmp"), &mut Opcoes::nova(n), LARGO, ALTO, k, 0xFF000000)?; }
    let mut b = Opcoes::nova(0); b.busca.por("cor"); b.escreve = true; b.aviso = Some("Salvo em C:\\MacBar.macbar".into());
    foto(&format!("{destino}\\opcoes-busca-{tom}.bmp"), &mut b, LARGO, ALTO, k, 0xFF000000)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn linhas() -> Vec<L> { (0..ABAS.len()).flat_map(|a| pagina(a, &Sabe { pontas: vec!["x".into()], ..Default::default() })).flat_map(|p| if let Parte::Grupo(g) = p { g } else { vec![] }).collect() }
    #[test] fn toda_linha_tem_ajuste_e_desenho() {
        for l in linhas() {
            assert!(!desenhos::de(l.icone).is_empty(), "{}", l.icone);
            match l.c {
                C::Chave(c) => assert!(matches!(ajustes::de_fabrica(c), Some(J::Sim(_))), "{c}"),
                C::Trilho(c, ..) => { let (a, b) = ajustes::limites(c); assert!(b > a && matches!(ajustes::de_fabrica(c), Some(J::Num(_))), "{c}"); }
                C::Escolha(c, o) => { let Some(J::Txt(p)) = ajustes::de_fabrica(c) else { panic!("{c}") }; assert!(o.iter().any(|o| o.1 == p), "{c}"); }
                C::Cor(c) | C::Tecla(c) => assert!(matches!(ajustes::de_fabrica(c), Some(J::Txt(_))), "{c}"),
                _ => {}
            }
        }
    }
    #[test] fn modelos_so_mexem_no_visual() {
        for (de, visual) in [(De::Dock, DOCK), (De::Barra, BARRA), (De::Inicio, INICIO)] { for m in modelos(de) { for (c, v) in m.1 { assert!(visual.contains(c), "{c}"); assert_eq!(std::mem::discriminant(&ajustes::do_texto(v)), std::mem::discriminant(&ajustes::de_fabrica(c).unwrap()), "{c}"); } } }
        for c in DOCK.iter().chain(DOCK_RESTO).chain(BARRA).chain(BARRA_RESTO).chain(INICIO).chain(INICIO_RESTO).chain(VIDRO) { assert!(ajustes::de_fabrica(c).is_some(), "{c}"); }
    }
    #[test] fn busca_sem_acento() {
        let s = Sabe::default();
        assert!(achar("icone dock", &s).iter().any(|a| a.0 == 4));
        assert!(achar("OPCAO buscar", &s).iter().any(|a| a.0 == 9));
        assert!(achar("zzzz", &s).is_empty());
        assert_eq!(passar(0.33, 0.05), 0.35);
        assert_eq!((quem("BarInk"), quem("Reach"), quem("StartIcon")), (P_BARRA, P_DOCK, 0));
    }
}
