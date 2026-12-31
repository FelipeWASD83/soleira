# Soleira

Estilos prontos para a barra de tarefas do Windows 11: da transparente a uma doca flutuante de vidro líquido, com a bandeja, o
relógio e os ícones do próprio Windows.

**Em construção.** Já existe o programa, com nove estilos, um por monitor, dois deles docas completas. Faltam a janela de
ajustes e o instalador. O que foi provado e o que falta está em [docs/pesquisa-barra-de-tarefas.md](docs/pesquisa-barra-de-tarefas.md).

## Usar

Abra `Soleira.exe`, com `soleira_tap.dll` na mesma pasta. Ela veste a barra e põe um ícone perto do relógio: é lá que se troca de
estilo. Para ter a barra do Windows de volta: "Sair" no menu, **Ctrl+Alt+Shift+B**, ou "Devolver a barra do Windows" no Menu
Iniciar. Os dois últimos funcionam mesmo com o programa travado.

Também dá para mandar pela linha de comando:

```
Soleira.exe --style color --monitor 0 --set color=#10182f-#5b2350,opacity=0.9
```

Estilos: `transparent`, `frosted`, `color`, `floating-glass`, `floating-frosted`, `islands-glass`, `islands-frosted`,
`dock-glass`, `dock-frosted`. Ajustes: `color` (uma cor, duas com traço, ou `wallpaper`), `music` (`on` pega a cor da capa), `opacity`, `blur`, `refraction`, `corners`, `height`, `gap`, `icons` (tamanho dos
ícones da doca) e `default`, que volta ao padrão.

Com uma janela encostada na barra ou um painel aberto o estilo muda sozinho. Para escolher ou desligar:
`Soleira.exe --when window=frosted,panel=auto`, `--when change=off`.

Os três ícones do Windows na doca trocam de desenho: `Soleira.exe --icon start=house,files=box,trash=can`, e `=windows` devolve.

Feita em Rust, com Direct3D 11. Uma DLL pequena em C++ cuida da única coisa que só dá para fazer dentro do Explorer: deixar o
fundo da barra transparente, e devolver como estava.

Licença MIT.
