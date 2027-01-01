# MacDesk

A área de trabalho no visual dos apps Mac: papel de parede, ícones, pilhas e menu próprios. Escrito em Rust, sem dependências além do Windows.

Ela **cobre** a área de trabalho do Windows, sem esconder nem mudar nada nela. Desligou, fechou ou caiu, a do Windows já está ali.

- Mostra os mesmos arquivos da área de trabalho e o mesmo papel de parede, em cada monitor.
- Lembra o lugar de cada ícone por monitor. Se um monitor é desligado, os ícones dele ficam emprestados no principal e voltam depois.
- Pilhas por tipo, tamanho e ordem dos ícones: botão direito no fundo.
- O menu do botão direito é todo nosso, com as opções dos outros programas dentro dele.
- Janelas próprias para Papel de parede (galeria, encaixe, cor, troca automática), Telas (mapa para arrastar, resolução, frequência, escala, orientação) e Propriedades. Mudança de tela sem resposta em 15 segundos se desfaz.
- Copiar, mover, renomear e apagar com janela própria: andamento com pausa, perguntas de conflito e Ctrl+Z. O que não cabe na Lixeira nunca é apagado de vez sem perguntar.
- Executar próprio no Win+R: sugere programas, pastas e recentes, e mostra os erros nele mesmo.
- Pastas abrem no explorador padrão (o MacFiles, se for o caso).
- MacTV dentro: o widget que troca entre conjuntos de telas, com editor, atalhos e som. O MacTV separado, se houver, sai e deixa os cenários para este.
- MacTask dentro: o gerenciador de tarefas, também pelo botão direito da área de trabalho.
- MacView dentro, reescrito: fotos e vídeos pela placa de vídeo. Abre com `MacDesk.exe --ver arquivo` ou por "Ver no MacView", no botão direito. Por enquanto só em português.
- MacSnap dentro, reescrito: captura de área, janela, tela, rolagem e texto, gravação e editor.
- MacFiles dentro, reescrito: pastas em guias, busca, zip, Espiar, e as janelas de Abrir e Salvar dos outros programas.

## Instalar

Baixe `MacDesk-Instalador.exe` na página de versões. Ele instala na conta da pessoa, sem pedir administrador, e sai por Aplicativos instalados.

O MacDesk busca versão nova a cada hora e só atualiza quando a pessoa pede, pela barra, pelo aviso ou em Ajustes > MacDesk > Atualização. Enquanto este repositório for privado, a busca usa o `gh` já entrado na conta. Como publicar: [notas/publicar.md](notas/publicar.md).

## Usar

`MacDesk.exe` liga, e passa a abrir com o Windows. `MacDesk.exe --sair` fecha tudo sem mudar as escolhas. `MacDesk.exe --desligar` desliga a área de trabalho, assim como "Voltar à área do Windows" no botão direito e a chave em Ajustes > Módulos do MacBar.

## Compilar

    cargo test
    cargo build --release

Prova sem tocar na área de verdade: `MacDesk.exe --teste <pasta> x,y,largura,altura` abre uma janela com outros ajustes; `MacDesk.exe --teste --desligar` a fecha.
