# Pesquisa: vestir a barra de tarefas do Windows 11 sem quebrar o Explorer
Data: 2026-12-29 · Projeto: soleira · Windows 11 26H2, build 26300.10251

## Pergunta
Dá para ter barra transparente, vidro líquido atrás dos ícones nativos e uma doca de vidro com a bandeja do Windows, com o
mínimo possível dentro do Explorer?

## Recomendação
- **Vidro e doca fora do Explorer**, em Direct3D 11, numa janela da Soleira logo atrás da barra.
- **Fundo da captura:** `Windows.Graphics.Capture` do monitor com uma lista de janelas deixadas de fora
  (`SetWindowExclusionList`). O vidro não se enxerga e continua aparecendo em prints e gravações.
- **Transparência:** uma DLL mínima em C++ (`tap/`), pela porta oficial de diagnóstico do XAML, que só põe opacidade zero nos
  retângulos do fundo e devolve o valor exato quando a Soleira fecha ou cai.
- **Esconder os botões na doca:** região na janela da barra (`SetWindowRgn`), de fora, deixando só a bandeja.

## Candidatos avaliados

**Transparência pelo que o Windows oferece de fora** (`SetWindowCompositionAttribute`, DWM). Funcionava até o Windows 10. No
11 o fundo é desenhado em XAML dentro do Explorer, e nenhuma janela de fora o alcança. Descartado.

**XAML Diagnostics, a porta usada pelo TranslucentTB** (GPL-3.0, 2026.4). API oficial da Microsoft para ferramentas de XAML.
Escolhido, com uma diferença: a árvore só é acompanhada durante a busca pelas peças. Acompanhar o tempo todo faz o Windows
guardar registro de cada elemento que a barra cria. Nenhum código do TranslucentTB foi copiado.

**Hooks de função, como no Windhawk** (GPL-3.0; cada mod com a sua licença). Dá muito mais poder e quebra mais: depende de
símbolos da Microsoft a cada build e já causou laço de quedas nesta. Descartado para a base.

**Trocar `Visibility` das peças.** Descartado de vez: `Collapsed` provocou laço de quedas ao iniciar o Explorer e "Layout
cycle detected" na 26300. A Soleira só mexe em opacidade.

**Vidro fora da captura com `WDA_EXCLUDEFROMCAPTURE`** (o jeito do Liquid Glass e da Orla). Some de prints, gravações e
compartilhamento. Fica como plano B para um Windows sem a lista de exclusão.

## O que se sabe de problema na 26300
- TranslucentTB: quedas `0xC000027B` no `Windows.UI.Xaml.dll` (#1369, #1391), inclusive na 26300.10251 com gesto da Visão de
  Tarefas; o autor atribui ao Windows. Ícones que somem ao trocar de área de trabalho virtual, mesmo só com "clear" (#1452).
  Barra preta (#1453). Tempo esgotado ao ligar o PC (#1455).
- Windhawk: #8769 (laço de quedas com `Collapsed`), #8878 (ciclo de layout na 26300.10251), #5049 (peça da bandeja mudou de
  tipo na 26300), #9376 (região que deixa o clique passar atrapalha o esconder automático).
- A 26H2 deixa mover e redimensionar a barra: o lado e a altura não podem ser supostos.

## O que eu testei

**Correção de 30/12/2026.** As fotos e os custos da tela real em 29/12 são de um vidro que **se enxergava**: a lista de exclusão
era entregue com a janela ainda escondida, e o Windows responde "ok" e ignora. Com um quadro só não aparecia; com centenas, o
vidro virava uma cor chapada (azul, rosa). Corrigido, provado no Windows Sandbox e refotografado na tela real no mesmo dia; **a
tabela de custo abaixo ainda é a antiga e precisa ser refeita**.

### No Windows Sandbox (30/12/2026)
O `explorer.exe` e o `Taskbar.View.dll` de lá são idênticos, byte a byte, aos do PC (o Sandbox se apresenta como 26100, com a
mesma revisão 10251). Baterias em `tools/sandbox/`.

| Prova | Resultado |
| --- | --- |
| DLL no Explorer de verdade | Fundo transparente em 4 a 97 ms; na volta, a foto é idêntica à original, pixel por pixel. |
| Programa morto à força, dez vezes seguidas | A barra volta sozinha, idêntica. |
| Explorer congelado enquanto o programa morre | A barra volta quando ele acorda. |
| Pedido com o Explorer congelado | O Windows recusa na hora ("não encontrado"), nada muda, e o pedido seguinte funciona. |
| Explorer lento (acordado 10% do tempo) | Funciona e volta. |
| Explorer reiniciado com a DLL dentro | O novo nasce com a barra original e aceita a DLL. Reaplicar sozinho é da etapa b. |
| Trocar o tema com a barra transparente | Continua transparente; a volta é a do tema novo. |
| Janela maximizada e Iniciar aberto | A transparência continua, e o vidro também. |
| DLL, vidro, ilhas e doca juntos | Funcionam nos dois temas. |
| O vidro se enxerga? (`soleira-proof selfie`) | 0% com a janela visível ao entregar a lista; 50% a 100% com ela escondida. |
| Fundo colorido e texto rolando | 160 quadros em 5 s e o vidro fiel ao que está atrás. |
| Quedas do Explorer registradas | Nenhuma. |

### A etapa b no Windows Sandbox (30/12/2026, build 26100)
Baterias em `tools/sandbox/`. "Volta idêntica" é 0 ponto diferente da barra original, sem contar o relógio.

| Prova | Resultado |
|---|---|
| Sair, morto à força, travado com o atalho, travado com `--restore`, travado com o item do Menu Iniciar | volta idêntica nas cinco |
| Explorer congelado e lento | nenhuma queda |
| Explorer cai uma vez, duas vezes, e uma vez num Windows não conferido | veste de novo; desliga e avisa; desliga e avisa |
| Tela cheia por cima | o vidro dorme e acorda igual |
| Janela protegida contra captura atrás da barra | fosco no lugar, sem preto |
| Placa perdida (simulada: o programa recebe o mesmo erro) | fosco no mesmo quadro, vidro de volta em segundos |
| Resolução trocada duas vezes, barra que se esconde, tema ao vivo, sem transparência | certas nas fotos |
| Cinquenta janelas abertas de uma vez | 0,11 s de processador |
| Contraste do texto, sete estilos, dois temas, quatro fundos | 4,5 ou mais, menos nos dois casos abaixo |
| Memória | 6 MB privados no fosco, 43 MB no vidro |

Abaixo de 4,5: Transparente no tema claro com texto preto por trás (nada separa preto de preto sem embaçar, e aí não é
transparente); Cor no mesmo caso, com a cor de destaque do Windows: 4,2.

Não deu para provar ali: mais de um monitor, HDR, barra em outro lado, suspensão, troca de escala (o Sandbox recusa) e reinício de
verdade do driver.

### A etapa c, a doca, no Windows Sandbox (30/12/2026, build 26100)
Baterias em `tools/sandbox/`, com mouse e teclado simulados. Ao fechar, a barra voltou com 0 ponto diferente em todas.

| Prova | Resultado |
|---|---|
| Abrir 14 vezes seguidas (`births`) | a doca sempre veio, em 1,0 a 1,2 s |
| Mouse, menus, arrastar, fixar e soltar (`hands`) e teclado (`dock-keys`) | certos |
| Arquivo na Lixeira, cinco vezes (`bin`); ícones trocados e devolvidos (`icons`) | certos |
| Programa morto em momentos diferentes (`dead`) | a barra inteira volta sozinha |
| Barra que se esconde, três voltas (`dock-hide`) | volta igual, com a bandeja cheia; fica enquanto o mouse está nela; sai depois |
| 40 fixados e 50 janelas (`crowd`), em 2734 e em 982 pixels de largura | encolhe; o resto vai para "Mais programas"; 72 a 75 MB privados |
| Resolução trocada com a doca ligada (`screen`) | certa nas fotos |
| Contraste da bandeja, duas docas, dois temas, quatro fundos | pior caso 6,2 |
| Explorer congelado, trocando de estilo e saindo (`slow`) | não prende mais |

Abrir a captura leva de 36 a 154 ms ali. Feito no laço, era um soluço no começo de cada volta da barra; numa thread, nenhuma
volta do laço passou de 50 ms ao esconder e voltar.

Trocar de estilo deixava a barra sem fundo por um quadro: a roupa antiga saía antes de a nova chegar à tela. Agora ela sai 20 ms
depois, e o buraco não apareceu em nenhuma de nove trocas filmadas.

**Travadas soltas do laço, de 50 ms a 4,3 s:** apareceram em rodadas soltas, em passos diferentes, e na pior delas uma prova da
`hands` falhou. Causa provável: o diário, que era escrito dentro do laço numa pasta compartilhada com o PC, com uma compilação
grande usando o disco dele. Numa delas o evento levou 1157 ms e os passos medidos somaram 42 ms. Repetidas sem a compilação e com
a placa a 98%, `hands` (duas vezes) e `icons` não tiveram nenhuma. O diário passou para o disco do Sandbox. Não se provou com a
compilação ligada de novo.

Não deu para provar ali: os lados da barra (só por teste unitário), dois monitores, 250 Hz e HDR. No filme a 32 Hz, o painel fica
um quadro atrás dos ícones quando a doca começa a sair: conferir na tela real.

**Limites:** o selo que um programa comum põe sobre o próprio ícone não é visível de fora (a quantidade de avisos que a barra
diz, sim). Esconder sozinha é uma opção do Windows e vale para todas as barras.

### A doca na tela real (30/12/2026, build 26300)
Passeio de `tools/tour-dock.py`: vidro no de 3440 × 1440, 250 Hz e HDR; fosca no de 1080 × 1920, 144 Hz.

- Nasceu, fez a onda e mostrou os nomes nos dois, sem nenhuma volta do laço acima de 50 ms, em duas aberturas completas.
- Dez segundos parada: 0,09 s de processador (0,9% de um núcleo) e 84 MB privados. O vidro desenhou uns 20 quadros por segundo,
  porque o papel de parede se mexe; a fosca, nenhum quadro nosso.
- **Defeito achado ali:** ao sair, a barra era devolvida antes de a doca sumir, e os ícones do Windows apareciam por cima dela.
  Corrigido e filmado no Sandbox.
- A barra voltou igual, menos a lupa da pesquisa: volta cinza e recupera a cor sozinha (uma vez, medida, em menos de dois
  minutos). Só acontece depois de uma doca; o motivo não foi achado.
- Não visto ali: janelas ao vivo, menus e arrastar, porque o passeio não clica e só havia uma janela aberta.

### Na tela real, com o vidro corrigido (30/12/2026)
No PC de verdade (RTX 5070, 3440 × 1440 a 125%, 250 Hz, HDR ligado), tema escuro, sem ninguém tocando. O TranslucentTB estava
fechado: a transparência veio da DLL da Soleira, na primeira vez dela no Explorer do PC.

| Prova | Resultado |
| --- | --- |
| O vidro se enxerga? (`selfie`, com HDR) | 0% com a janela visível ao entregar a lista; 98% sem a lista ou com a janela escondida. |
| Barra inteira, ilhas, Iniciar aberto, doca, monitor em pé | O vidro mostra o papel de parede animado, sem cor chapada, com 83 a 176 quadros por foto. |
| Fundo colorido, claro e de blocos, em movimento | 227 a 239 quadros em 5 s, fiel ao que está atrás. |
| Volta | Mesmo Explorer, mesma janela, mesma posição. Só mudaram o relógio e o brilho de um quadrinho do ícone do Iniciar (196 pixels), que tinha acabado de ser aberto: inferência, não conferido. |
| Fundo claro com tema escuro | Legível, mas cinza e apagado. É acerto da etapa b. |
| Processador com blocos rolando | 24,6% de um núcleo, contra 1% a 4% nas outras. Uma medida só, com compilações abertas: conferir ao refazer o custo. |

### O vidro refeito (30/12/2026)
Fotografado na tela real com a DLL ligada: barra, ilhas, Iniciar aberto, doca, onda, três fundos em movimento e o monitor em pé na
0.2.0; barra, ilhas e doca de novo na 0.2.1. O vidro não se enxerga (0%), o Explorer é o mesmo, e o recorte da barra voltou. A
lupa da pesquisa apareceu branca, e na rodada anterior era colorida: causa não conferida (a DLL só muda o fundo). O custo com
a placa livre continua por medir; com a Unreal aberta, cada quadro levou de 0,20 a 0,46 ms de placa e o processador ficou entre
0,8% e 5,6% de um núcleo. Os 24,6% com blocos rolando não se repetiram: deu 5,3%.

O contraste foi medido nas fotos em memória da 0.2.1. Ele é do branco sobre a faixa do meio das
ilhas, onde ficam relógio e ícones, no pior ponto de cada foto.

| Fundo | Pior ponto | Mediana |
| --- | --- | --- |
| Papel de parede quase preto | 9,6:1 | 17,1:1 |
| Escuro | 11,5:1 | 12,3:1 |
| Colorido forte | 4,6:1 | 5,8:1 |
| Claro, com tema escuro | 5,9:1 | 6,7:1 |
| Blocos de texto, com tema escuro | 6,4:1 | 7,1:1 |

### Na tela real (29/12/2026)
No mesmo PC, com ninguém usando, sem injetar nada no Explorer. O TranslucentTB estava ligado e era ele quem deixava o fundo da
barra transparente. O vidro ainda tinha o defeito: valem as posições, as voltas e as formas de captura, não a aparência.

| Prova | Resultado |
| --- | --- |
| Vidro atrás da barra nativa | Fica logo atrás dela, com os ícones nítidos por cima. Barra inteira e ilhas. |
| Abrir o Iniciar | O vidro continua no lugar na foto. Numa das três vezes ele precisou ser recolocado atrás da barra. |
| Prints com a lista de exclusão | O vidro aparece em `Windows.Graphics.Capture`, em GDI e na duplicação de tela. |
| Prints com `WDA_EXCLUDEFROMCAPTURE` | O vidro some; ficam só os ícones. |
| Doca com a bandeja nativa | A região deixa só a bandeja; a doca aparece no meio e o vidro atrás da bandeja. |
| Volta | O recorte da barra voltou idêntico em todas as vezes, com as peças nas mesmas posições e o mesmo Explorer. |
| Fundo claro e texto atrás | Com tema escuro, o vidro precisa continuar escuro: relógio e ícones nativos são brancos. |

Custo (**a refazer**, ver a correção acima; 9 s cada; a placa é medida pelo contador do Windows):

| Situação | Quadros por segundo | Placa: Soleira | Placa: compositor do Windows | Processador, de um núcleo |
| --- | --- | --- | --- | --- |
| Sem a Soleira | 0 | 0% | 8,5% e 9,4% | 0% |
| Papel de parede animado, limite 60 | 30 | 0,5% | 9,7% | 1,4% |
| Papel de parede animado, limite 250 | 30 | 0,7% | 10,9% | 0,7% |
| Nada muda atrás do vidro | 0 (2 quadros em 9 s) | 0% | 10,0% | 1,6%, com a abertura |
| Doca, papel de parede animado | 30 | 0,7% | 10,8% | 2,1% |

Cada quadro custa perto de 0,2 ms de placa. Memória: 17 a 26 MB na RAM e 124 a 137 MB reservados.
Da 1.0.1 à 1.2.2 quem olha embaixo da doca reservava mais 217 MB (e 225 na placa); medido e tirado na 1.2.3 com `soleira-proof weight`: 305 MB para 87.

Antes do Sandbox, a DLL da transparência foi testada num processo de mentira com XAML próprio (`tap/test/host.cpp`): escondeu em até 18
ms, devolveu o valor exato (inclusive "nunca definido") e fez isso também com o programa morto à força, dez vezes. O retângulo
com o mesmo nome fora do fundo não foi tocado.

**Não testado:** a DLL com o TranslucentTB ligado (dois vestindo a mesma barra brigam); Teams, Discord e OBS (só as três
formas de captura que eles usam); vídeo protegido; clique na doca, que ainda é só desenho; congelar o fundo durante um print e
usar só o papel de parede como fundo, que deixaram de ser necessários com a lista de exclusão; a área de trabalho inteira
parada, porque o papel de parede dali é animado; horas seguidas de uso.

### A etapa b na tela real (30/12/2026, build 26300, dois monitores)

Primeira rodada (0.3.0), os sete estilos em 3440 × 1440 com HDR e em 1080 × 1920: a barra voltou igual nos dois (diferença de no
máximo 1 em 255). Três defeitos, que o Sandbox não mostrou:

| Defeito | Causa medida | Conserto |
|---|---|---|
| Barra parada 5 s no meio da primeira troca para vidro | O driver compila os shaders no primeiro uso: 0,8 s na placa dedicada, 4,1 s no vídeo integrado, onde está o monitor em pé | A placa é preparada numa thread. Com o driver a frio, a espera do laço caiu para 1,2 ms (`birth`) |
| Soluço de 60 a 120 ms na troca, mesmo com a placa pronta | Abrir a captura e dar o primeiro quadro | A forma muda no fosco e o vidro só nasce com tudo parado |
| Números do RivaTuner sobre a barra | Ele entra em todo programa que desenha: 13.489 pontos escritos (`overlay`) | Export documentado por ele: 0 pontos, com ele dentro do processo |

Segunda rodada (0.3.1): os sete estilos certos nos dois monitores, volta com 0 ponto diferente, sem números do RivaTuner e nenhuma
volta do laço acima de 50 ms com a barra em movimento (uma de 58 ms, parada). O filme da troca terminou antes de ela começar: na tela
real, a troca em movimento ainda não foi vista quadro a quadro, só no Sandbox.

### A etapa d no Sandbox (30/12/2026, build 26100)

| O quê | Medido |
|---|---|
| Maximizar, restaurar, encostar, soltar | Uma troca de estilo em cada passo, e o vidro volta igual (0 ponto diferente) |
| Janela arrastada pelo título até a barra | Nada muda enquanto está na mão; muda ao soltar |
| Vinte janelas, quarenta trocas em 4 s | Nenhuma troca de estilo no meio, e o estado certo no fim |
| Iniciar, busca, notificações, painel rápido | O tom do painel ao abrir e o estilo de volta ao fechar |
| Cinco papéis de parede nos dois temas | Contraste de 5,4 ou mais no vidro com tinta e de 8,9 ou mais no estilo Cor |
| Cada estilo em cada situação, nos dois temas | Contraste de 5,6 ou mais |
| Troca de cor | Perto de 3 s, em passos pequenos |
| Papel de parede animado sempre com a mesma cena | Nenhuma troca de cor em 23 s; outra cena, uma troca |
| Vinte músicas em cinco segundos | Quatro trocas, e a última fica |
| Papel de parede parado, estilo Cor | 0 quadros e 0 ms de processador em 8 s |

**Como o papel de parede é lido:** `PrintWindow` da camada que fica atrás dos ícones (`WorkerW`, ou `Progman`). Traz também o do
Wallpaper Engine, nos dois monitores, em perto de 60 ms e sem placa de vídeo, mesmo com janelas por cima. Copiar a tela pela
captura gráfica custava 51 MB e uma placa. Papel de parede animado não avisa quando muda: só nele a leitura se repete, a cada 20 s.

**A queda do Explorer.** Se um programa morre com a janela presa pelo título, e a DLL entra no Explorer outra vez depois disso, o
Explorer cai em segundos (`0xC000027B` no `Windows.UI.Xaml.dll`). Com a DLL de antes, dez quedas em dez repetições da sequência
original e uma em duas voltas da bateria `held`. Sem a DLL, ou com ela só dormindo lá, não cai. O conserto: a DLL entra uma vez e fica esperando o
próximo programa, em vez de entrar de novo. Depois dele, nenhuma queda. Não sei o que o Windows deixa quebrado por dentro.

**A janela que ninguém ouvia (primeira rodada na tela real, 30/12/2026).** Com janela maximizada, o vidro virou fosco uma vez no
monitor principal e nenhuma no outro. A Soleira só ouvia os movimentos da janela da frente, e a do teste abria sem o foco. O mesmo
passeio no Sandbox, com as animações do Windows ligadas, repetiu o defeito: 1 de 3. Ouvindo a thread de cada janela com botão na
barra, 3 de 3. Repetido na tela real às 23:56: 3 de 3 no monitor principal. No em pé a janela da pessoa já estava maximizada, e a
barra ficou no fosco o tempo todo, como deve.

**Quanto custa ouvir as janelas.** A seta do mouse também é uma janela, e cada passo dela sobre uma que é seguida chega ao laço. No
Sandbox, sem vidro, em ciclos de processador: zero com o mouse parado, uns 0,5% de um núcleo com ele andando. O custo é a entrega do
aviso: pular o resto da volta do laço não economizou nada (foi tentado e desfeito). Com vidro há também uma thread do driver da
NVIDIA dentro do processo, que acorda sozinha de vez em quando (perto de 0,3% de um núcleo): medir no PC com `tools/cost.py`.

**O azul que ninguém escolheu.** Na tela real, o estilo Cor ficou azul no monitor em pé, sobre um papel animado preto e cinza. A
leitura veio toda preta por um instante, e o programa usou a imagem escolhida no Windows, que fica escondida atrás do animado (o
matiz dela é o mesmo: -96 graus). Agora, com papel animado, essa imagem não entra na conta, e preto só vale depois de um minuto. O
Sandbox prova que um preto passageiro não muda a cor; o salto exato para a imagem escondida só apareceu na tela real, e lá o
conserto ainda não foi visto.

**A barra do Windows só pega o tom do papel de parede quando o tema muda**, não quando o papel muda: foto de referência pede uma
volta no tema antes (`Fresh`, em `stage.ps1`).

## Descobertas que mudam as próximas etapas
- **Entrar no Explorer uma segunda vez é o perigoso.** Uma versão nova da DLL ainda entra de novo num Explorer que já teve a
  velha: o instalador deve preferir trocar de versão com o Explorer novo (depois de entrar no Windows).
- **O recorte da barra não aguenta mudar durante o deslize.** O Explorer tira o recorte ao terminar de se esconder, e quem recorta
  enquanto ela volta deixa a bandeja sem ícones. Recortar só com ela parada, e manter uma linha em cada borda.
- A DLL fica no Explorer até ele reiniciar. O instalador precisa pôr cada versão num arquivo de nome diferente.
- **Só janela visível entra na lista de exclusão.** Escondida, o Windows aceita e ignora. Depois de aceita, sobrevive a esconder
  e mostrar de novo. Explorer reiniciado tem barra nova: a lista precisa ser entregue outra vez.
- Mesmo fora da captura, desenhar o vidro faz o Windows avisar que a tela mudou. O `Echo`, em `eye.rs`, separa esse aviso.
- Na 26300 a barra já nasce com uma região do tamanho dela. A volta precisa repor essa região, e não tirar.
- Com HDR, a captura precisa ser em ponto flutuante, e o branco do Windows tem de ser descontado.
- A pasta de fixados não tem todos os programas da barra (3 dos 5 daqui). Os botões da barra dizem o
  AppUserModelID de cada programa pela acessibilidade (`Appid: ...` no `AutomationId`), na ordem, e `shell:AppsFolder` dá o ícone.
- Relógio e ícones nativos seguem o tema do Windows, não o fundo. Vidro claro com tema escuro fica ilegível.

## Riscos e o que pode dar errado
- A lista de exclusão da captura está nos metadados da build 26300 e **não achei documentação pública**. A Microsoft pode
  mudar ou tirar. O programa precisa conferir a cada início e cair no plano B.
- As peças do fundo são achadas por nome e classe (`BackgroundFill`, `BackgroundStroke`, dentro de
  `Taskbar.TaskbarBackground`). Se mudarem, a DLL não acha nada e a barra fica original.
- Qualquer DLL no Explorer pode ser o gatilho de um defeito do próprio Windows. Daí o freio de emergência.
- Custo de sair: baixo. Fechar a Soleira devolve tudo; nada é gravado no Windows.

## Confirmado / inferência / incerto
Confirmado: tudo das tabelas de provas; a transparência e a volta, no Sandbox e no PC (no PC, uma rodada curta).
Inferência: Teams, OBS e gravadores mostram o vidro, porque usam uma das três formas de captura testadas. Acompanhar a árvore
só durante a busca evita o acúmulo que o TranslucentTB relata.
Incerto: a DLL com o TranslucentTB ligado ao mesmo tempo, e em semanas de uso.

## Fontes
- Metadados do Windows 26300 (`Windows.Graphics.Capture`) e `xamlOM.h` do SDK 10.0.26100: a API de exclusão e a porta do XAML.
- github.com/TranslucentTB/TranslucentTB, issues #1369, #1391, #1416, #1452, #1453, #1455, #1459 e notas da 2026.4.
- github.com/ramensoftware/windhawk-mods, issues #5049, #8769, #8878, #9376, #9401.
- pureinfotech.com/windows-11-26h2-taskbar-move-resize: mover e redimensionar a barra.

## Etapa e, no Sandbox (31/12/2026, versão 0.6.0)

A bateria `app` faz a vida inteira a partir do pacote, com mouse e teclado de verdade: 26 de 26 e nenhuma queda. As baterias
`falls`, `held` e `life` passaram na mesma versão.

- Janela aberta em 0,2 a 0,3 s. Parada, 0 a 31 ms de processador em 5 s.
- Memória privada: 19 MB na barra com um estilo sem vidro, 2 MB no vigia e 68 a 81 MB na janela, que é outro processo e devolve
  tudo ao fechar. Com o vidro aceso, 52 a 54 MB na barra.
- A `soleira_tap.dll` presa no Explorer não se apaga, mas se move: desinstalar deixa a pasta limpa e reinstalar em seguida veste a
  barra outra vez, sem reiniciar o Explorer.
- Não provado: a atualização pelo GitHub (não existe release ainda), leitor de tela (a janela não tem suporte) e a 0.6.0 na tela real.
