# MacDesk

A área de trabalho, a dock, a barra, o explorador de arquivos e as ferramentas do Windows, refeitos no jeito do Mac. Um programa só, escrito em Rust, sem dependências além do próprio Windows.

Com o MacDesk aberto, o Explorer do Windows pode ficar fechado. Se o MacDesk fechar ou cair, o Explorer volta.

## O que ele faz

**Dock e barra**
- Dock com aumento, prévias das janelas, pastas em leque ou grade, animação genie, números de avisos e uma por monitor.
- Barra do topo com os menus do programa, Editar, Ir e Janela, bandeja, relógio, música, Wi-Fi, Bluetooth, som e bateria.
- Menu Iniciar, busca de aplicativos, arquivos e web, Mission Control, áreas de trabalho, Alt+Tab, timer e pomodoro.

**Área de trabalho**
- Ícones por monitor, pilhas por tipo e menu próprio no botão direito.
- Papel de parede com galeria, cor e troca automática.
- Lixeira, Executar (Win+R), Propriedades, emojis (Win+ponto) e histórico da área de transferência.
- Copiar e mover com pausa, perguntas de conflito e Ctrl+Z.

**MacFiles**: pastas em guias, cinco visualizações, grupos, busca, zip, Espiar com a barra de espaço, e as janelas de Abrir e Salvar dos outros programas.

**MacSnap**: captura de área, janela, tela, rolagem e texto, gravação de tela e editor.

**MacView**: fotos e vídeos pela placa de vídeo.

**MacTask**: processos, desempenho e programas que abrem com o Windows.

**MacTV**: um widget que troca entre conjuntos de telas, para jogar ou ver filme na TV.

**Ajustes**: uma janela só para tudo, e as configurações do Windows mais usadas: rede, Bluetooth, som, telas, energia, mouse, teclado e aplicativos.

Cada parte pode ser ligada ou desligada em Ajustes > MacDesk > Módulos.

## Instalar

1. Baixe `MacDesk-Instalador.exe` na [última versão](https://github.com/andrigooliveira/MacDesk/releases/latest).
2. Abra e clique em Instalar. Não pede administrador.

O instalador ainda não tem assinatura digital paga, e o Windows pode avisar que não o reconhece. Para remover, use Aplicativos instalados: o Windows volta a ser como era e os seus ajustes ficam guardados.

O MacDesk busca versão nova a cada hora e só atualiza quando você pede. Cada versão é assinada, e ele recusa um arquivo que não confira.

## Bom saber

- Feito e testado no Windows 11.
- Por enquanto, só em português.
- Está no começo. Aplicativos da loja ainda precisam do Explorer, e o MacDesk o abre sozinho quando for o caso.
- Sem conta e sem estatísticas de uso.

## Compilar

    cargo test
    cargo build --release

`MacDesk.exe --teste <pasta> x,y,largura,altura` abre uma janela de prova com outros ajustes. Como publicar uma versão: [notas/publicar.md](notas/publicar.md).

Projeto pessoal e independente, sem vínculo com a Apple ou a Microsoft.
