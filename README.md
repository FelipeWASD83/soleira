# Soleira

Estilos prontos para a barra de tarefas do Windows 11: da transparente a uma doca flutuante de vidro líquido, com a bandeja, o
relógio e os ícones do próprio Windows.

São nove estilos prontos, um para cada monitor, e quantos seus você quiser guardar. O que foi provado e o que falta está em
[docs/pesquisa-barra-de-tarefas.md](docs/pesquisa-barra-de-tarefas.md).

## Instalar

Do pacote `Soleira-<versão>-win-x64.zip`: extraia e rode `powershell -ExecutionPolicy Bypass -File install.ps1`. Não pede
administrador. Para tirar, o mesmo com `-Remove`: a barra volta a ser a do Windows.

Do código: `powershell -ExecutionPolicy Bypass -File tools\install.ps1` (Rust e as Build Tools do Visual Studio).

## Usar

Abra a Soleira pelo Menu Iniciar. Em cima estão os seus monitores; embaixo, os estilos, desenhados sobre o seu papel de parede.
Passar o mouse experimenta na barra, clicar aplica, e dá para desfazer por 15 segundos (ou com Ctrl+Z). Ao lado ficam os ajustes,
a cor, as situações e os atalhos. Mexer num estilo pronto cria uma cópia sua, e o pronto continua como era.

O ícone perto do relógio abre a janela com um clique; com o botão direito, traz os favoritos, pausar e sair. Fechar a janela não
fecha a Soleira.

O Iniciar da doca (e a tecla Windows) abre o menu da Soleira: escreva o que quer abrir, ou arrume os seus fixados. Prefere o do Windows?
Clique com o botão direito no risco da doca e desligue "Menu Iniciar da Soleira".

Para ter a barra do Windows de volta: "Pausar" ou "Sair" no ícone, **Ctrl+Alt+Shift+B**, ou "Devolver a barra do Windows" no Menu
Iniciar. Os dois últimos funcionam mesmo com o programa travado.

Um estilo seu vira um arquivo `.soleira` em "Exportar", e entra em outro PC em "Importar". O arquivo é só dado: nada nele roda.

Também dá para mandar pela linha de comando:

```
Soleira.exe --style color --monitor 0 --set color=#10182f-#5b2350,opacity=0.9
```

Estilos: `transparent`, `frosted`, `color`, `floating-glass`, `floating-frosted`, `islands-glass`, `islands-frosted`,
`dock-glass`, `dock-frosted`. Ajustes: `color` (uma cor, duas com traço, ou `wallpaper`), `music` (`on` pega a cor da capa), `opacity`, `blur`, `refraction`, `corners`, `height`, `gap`, `icons` (tamanho dos
ícones da doca) e `default`, que volta ao padrão.

Com uma janela encostada na barra ou um painel aberto o estilo muda sozinho. Para escolher ou desligar:
`Soleira.exe --when window=frosted,panel=auto`, `--when change=off`.

Os três ícones do Windows na doca trocam de desenho: `Soleira.exe --icon start=house,files=box,trash=can`, e `=windows` devolve. `--glass-icons on|off` liga ou
desliga os ícones de vidro. No canto do relógio, `--set tray-scale=0.9,tray-gap=40,tray-lift=4,tray-glass=off` muda tamanho, distância, altura
e vidro; o vidro só dele aceita `tray-height` (110 fica da altura da doca), `tray-corners`, `tray-pad`, `tray-tail`, `tray-space`, `tray-clear`, `tray-refraction`, `tray-blur`, `tray-shine`,
`tray-color` e `tray-opacity` (sem vidro, `tray-halo`). `--hide clock,date,network,sound,battery,keyboard,arrow,icons,notices,bell,desktop` esconde partes (`none` mostra tudo).

Feita em Rust, com Direct3D 11. Uma DLL pequena em C++ cuida da única coisa que só dá para fazer dentro do Explorer: deixar o
fundo da barra transparente, e devolver como estava.

Licença MIT.
