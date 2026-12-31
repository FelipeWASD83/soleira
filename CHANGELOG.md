# Changelog

## 1.2.3 (31/12/2026)

- **A barra aparece junto com o Menu Iniciar por cima do que está em tela cheia**, e volta para trás dele quando o menu fecha.
- **Muito menos memória:** quem olha se a doca tampa alguma coisa reservava 217 MB no programa e mais ou menos o mesmo na placa de vídeo, e no
  programa a reserva ficava para sempre. As respostas são as mesmas, sem essa reserva.

## 1.2.2 (31/12/2026)

- **Com um jogo ou um filme em tela cheia, a tecla Windows abre o Menu Iniciar da Soleira**, e não mais o do Windows. Ao fechar, o teclado volta para
  o que estava na tela.

## 1.2.1 (31/12/2026)

- **O vidro do canto do relógio pode ter a altura da doca**, alinhado com ela em cima e embaixo. No fim do controle de altura ele acompanha a
  doca quando ela muda de tamanho, e o que está nele sobe para o meio, até onde a barra do Windows deixa. Os cantos vão até a metade da altura.

## 1.2.0 (31/12/2026)

- **Menu Iniciar de vidro líquido**, nos estilos de vidro: o que está atrás dobra na borda e aparece borrado no miolo. Nos estilos foscos ele
  continua fosco, e dá para desligar em "Programa".
- **Canto do relógio com tamanho e vidro próprios**: tamanho até 200% (o que couber na barra), espaço entre as partes, altura, cantos, folga
  dos dois lados, transparência, força do vidro, desfoque, luz da borda e cor, sem mexer no resto da barra. Um botão põe tudo como veio.
- O ícone de vidro do Brave não leva mais placa.
- **Ícone novo para o Explorador de Arquivos**, "Pasta de vidro": uma pasta de vidro âmbar com as folhas aparecendo por trás. Em "Ícones da
  doca", ou com `--icon files=glass`.

**Corrigido**
- A janelinha dos ícones ocultos abria com um pedaço para fora da tela quando a seta ficava perto da ponta.
- Com o canto aumentado, o fundo que acende sob o mouse era cortado pela barra.

## 1.1.0 (31/12/2026)

- **Ícones de vidro** na doca e no Menu Iniciar da Soleira: quem já tem placa, como a maioria dos apps, ganha uma de vidro com a cor
  dele, cantos bem redondos, borda acesa e o desenho em relevo. O botão Iniciar, os apps do Windows e todo ícone com forma própria ficam sem
  placa, com o vidro no próprio desenho. Funciona com qualquer programa, a partir do ícone que ele já tem. Dá para desligar em
  "Ícones da doca" ou no menu da doca.
- **Mais controle do canto do relógio**, em todos os estilos: tamanho, distância da ponta, subir ou descer, e o vidro (ou o fundo) atrás dele
  pode ser desligado.
- **Cada parte do canto pode sumir**: relógio, data, internet, som, bateria, teclado, seta dos ícones ocultos, ícones de programas,
  microfone e câmera em uso, sino e mostrar a área de trabalho. O que sobra se junta, e tudo volta ao fechar o programa.

## 1.0.2 (31/12/2026)

**Mudou**
- A doca não some mais por causa de nuvem, fundo desfocado ou grão de vídeo embaixo dela. Só sai da frente de texto, ícone, caixa, botão ou
  imagem com detalhe.

## 1.0.1 (31/12/2026)

**Mudou**
- "Só sair se tampar algo" enxerga melhor: caixa de texto vazia, botão, cartão e texto apagado agora contam, mesmo quase da cor
  do fundo. Linha que divide a tela, fundo liso e granulado, não.
- Com uma janela maximizada, a doca vai embora se o mouse estiver longe dela, mesmo perto da borda de baixo. Antes a faixa inteira a
  segurava ali.

## 1.0.0 (31/12/2026)

Um Menu Iniciar novo, e a doca por cima das janelas.

**Novo**
- **Menu Iniciar da Soleira**: sai da doca, já recebe o que você escreve e acha programas, ajustes do Windows e pastas. Tem
  Fixados (arraste para mudar a ordem), Todos em ordem alfabética e Recentes, que só aparecem quando você abre a aba. Abre
  pela doca e pela tecla Windows. Para voltar ao do Windows, basta desligar no menu da doca ou na janela.
- **Por cima das janelas**: a doca não reserva mais espaço. Com uma janela maximizada ela se esconde, e volta quando o
  mouse passa pela parte de baixo da tela.
- **Só sair se tampar algo**: a doca olha o que está embaixo dela e só se esconde se houver algo para tampar.
- **Canto do relógio**: escolha o que aparece ali, e use as opções que o menu do Windows não oferecia com a barra recortada.

## 0.6.0 (31/12/2026)

A janela, os seus estilos e o instalador.

**Novo**
- **Janela da Soleira**: os seus monitores em cima e os estilos embaixo, desenhados sobre o seu papel de parede com o mesmo vidro
  da barra. Passar o mouse experimenta, clicar aplica, e dá para desfazer por 15 segundos.
- **Ajustes com efeito na hora**: vidro, desfoque, tamanho, altura, cantos, distância, cor (uma ou duas, com opacidade), e a volta
  ao padrão com um clique.
- **Meus estilos**: guardam os dois monitores, as situações, as cores e os ícones da doca. Dá para renomear, duplicar, atualizar,
  apagar com desfazer, exportar e importar. Mexer num estilo pronto cria uma cópia sua, e o pronto não muda.
- **Favoritos e atalhos**: um para ir ao próximo favorito e um para cada estilo. Avisa quando o atalho já é do Windows, da Ilha,
  da Orla, do Leme ou de outro programa.
- Clique no ícone perto do relógio abre a janela; o menu do botão direito ganhou os favoritos e "Pausar".
- **Instalador**, atalho no Menu Iniciar, abrir com o Windows, e aviso de versão nova dentro do programa.

**Mudou**
- Escolher um estilo pronto agora sempre traz ele como foi feito. O que você tinha ajustado antes virou um estilo seu.

## 0.5.0 (30/12/2026)

A barra reage ao que você faz, e a cor acompanha.

**Novo**
- **Situações**, por monitor: com uma janela maximizada ou encostada na barra, o vidro e o transparente viram o fosco da mesma
  forma; com o Iniciar, a busca ou um painel aberto, a barra pega o tom do painel; em tela cheia ela some e congela. A troca é
  suave, espera você soltar a janela e não pisca quando muitas janelas passam.
- Dá para desligar as situações ou escolher o estilo de cada uma, no menu perto do relógio ou com `--when`.
- **Cor do papel de parede**: o estilo Cor nasce com duas cores tiradas do papel de parede, e não com a média cinzenta dele. Nos
  outros estilos ela pode entrar como uma tinta leve. Papel de parede animado também vale, e a cor só muda quando ele muda de
  verdade.
- **Cor da capa da música**, desligada até você ligar. Sem capa ou sem música, volta à cor de antes. Nada sai do PC nem é guardado.
- A cor nova chega em alguns segundos, nunca de uma vez.

**Corrigido**
- O Explorer caía se a Soleira fosse aberta de novo depois de um programa morrer com a janela dele presa no mouse. Já acontecia
  na 0.4.0.
- Se o Explorer demorasse a responder, a barra podia ficar sem o estilo até a Soleira ser aberta de novo.
- Com a placa de vídeo muito ocupada e o programa travado, a barra ficava sem fundo por vários segundos depois do resgate
  (Ctrl+Alt+Shift+B ou o item do Menu Iniciar). Agora ela volta na hora.
- Depois de Ctrl+Alt+Shift+B com o programa travado, às vezes o ícone perto do relógio não voltava. A barra voltava.

## 0.4.0 (30/12/2026)

A doca.

**Novo**
- Dois estilos novos, **Doca de vidro** e **Doca fosca**: um painel flutuante no centro, com os programas fixados na sua barra e
  os abertos. Relógio, bandeja e avisos continuam os do Windows, numa ilha do lado. Na primeira vez, o monitor principal ganha a
  de vidro, e os outros ficam com a barra fosca de antes.
- Os ícones crescem em onda com o mouse, pulam ao abrir, marcam quem está aberto e mostram a quantidade de avisos. Uma lente
  desliza até o programa em uso.
- Clique abre, alterna e minimiza; botão do meio abre outra janela; arrastar muda a ordem; soltar um arquivo num ícone abre com
  ele. No botão direito: recentes, tarefas do programa, fixar e soltar. Mexer nos fixados da doca não muda os da barra.
- Parar o mouse num programa mostra as janelas dele ao vivo, com botão de fechar. Muitas janelas viram uma lista com os nomes.
- Botão do Iniciar e Lixeira, vazia ou cheia. Arrastar um arquivo até ela joga fora, e o menu esvazia.
- **Outros desenhos para os ícones do Windows**: Iniciar (casinha, foguete, planeta, bússola, estrela, coração, patinha ou
  pontos), Explorador (pasta, gaveteiro, caixa ou livros) e Lixeira (lata, fogueira ou buraco). No botão direito do próprio
  ícone, ou em "Ícones da doca" no menu perto do relógio. O do Windows volta quando quiser.
- Esconder sozinha: a doca vem quando o mouse encosta na borda, junto com a bandeja.
- Win+número, Win+T e Win+B funcionam com a doca.
- Com muitos programas ela encolhe, e o que não couber vai para "Mais programas", com os abertos na frente.
- Altura, distância da borda, cantos, tamanho dos ícones, cor, opacidade, desfoque e refração se ajustam pela linha de comando,
  com volta ao padrão.

**Mudou**
- Se o programa morrer, a barra inteira volta sozinha também quando estava recortada para a doca.

**Corrigido**
- A barra que se esconde dava um soluço ao voltar, enquanto o vidro reabria os olhos.
- Trocar de estilo deixava a barra sem fundo por um instante.
- Trocar de estilo ou sair com o Explorer congelado prendia o programa por mais de 15 segundos.
- Em algumas aberturas a barra demorava a ser vestida, porque a pergunta feita a ela se perdia.

## 0.3.1 (30/12/2026)

**Corrigido**
- Na primeira vez que o vidro aparecia numa placa, a barra parava no meio da troca de estilo, por até 5 segundos num vídeo
  integrado. Agora a placa é preparada por fora, com o fosco no lugar até o vidro ficar pronto.
- A troca do fosco para o vidro dava um soluço: agora o vidro só entra depois que a barra parou de se transformar.
- O medidor do RivaTuner (MSI Afterburner) escrevia os números dele por cima da barra.

## 0.3.0 (30/12/2026)

Primeira versão que dá para usar: o programa `Soleira.exe`, ainda sem instalador e sem janela de ajustes.

**Novo**
- Sete estilos: Transparente, Fosco, Cor (lisa ou degradê), Flutuante e Ilhas, estes dois em vidro ou fosco.
- Um estilo por monitor, lembrado mesmo que o cabo troque de lugar, ou o mesmo em todos.
- Ícone perto do relógio, com menu para trocar estilo e cor, voltar ao padrão e devolver a barra do Windows.
- A troca de estilo é uma transformação: as peças de vidro se esticam, se fundem e se soltam.
- As ilhas acompanham os programas que abrem e fecham.
- Freio de emergência: se o Explorer cair duas vezes em cinco minutos, a Soleira se desliga, devolve a barra e avisa. Num
  Windows que ela ainda não conhece, uma queda já basta.
- Volta garantida: Ctrl+Alt+Shift+B e o item "Devolver a barra do Windows" no Menu Iniciar funcionam mesmo com o programa
  travado.
- Atrás de um jogo em tela cheia o vidro dorme. Sem placa, ou com vídeo protegido por trás, entra o fosco no lugar.
- Segue o tema claro ou escuro, a cor de destaque, o alto contraste e as opções de reduzir animação e transparência.
- Percebe o TranslucentTB, avisa e deixa a escolha com a pessoa.
- Em português e em inglês.

**Mudou**
- No tema claro, o vidro fica leitoso até perto da borda, e o relógio continua legível sobre fundo escuro.

## 0.2.1 (30/12/2026)

**Corrigido**
- O vidro realçava os blocos de compressão de papel de parede em vídeo, e aparecia um corte reto no meio da barra.

## 0.2.0 (30/12/2026)

**Novo**
- A doca desenha os programas da barra de verdade, na mesma ordem, inclusive os da Loja.
- O vidro em volta do programa ativo pega a cor do ícone dele.

**Mudou**
- O vidro ficou transparente: em fundo calmo mostra o desenho do papel de parede, e só embaça sobre texto e janelas.
- A luz da borda vem de um lado e volta pelo outro, em vez de um contorno igual em toda a volta.
- Ícones da doca do mesmo tamanho aparente, com sombra no formato de cada um, mais espaço entre eles e onda mais suave.
- Ilhas e doca mais arredondadas.

**Corrigido**
- Em fundo escuro o vidro parecia uma placa cinza.
- Com tema escuro sobre fundo claro, o vidro vira fumaça escura e os ícones brancos continuam legíveis.

## 0.1.1 (30/12/2026)

**Mudou**
- A peça que deixa o fundo da barra transparente passou pelo Explorer do Windows Sandbox, inclusive com ele congelado, lento e
  reiniciado, e sempre devolveu a barra igual.
- As provas rodam num Windows limpo, sem instalar mais nada.

**Corrigido**
- O vidro se enxergava na própria captura e, com o fundo se mexendo, virava uma cor chapada.

## 0.1.0 (29/12/2026)

Primeiras provas, ainda sem programa para usar.

**Novo**
- Vidro líquido atrás da barra de tarefas do Windows, que aparece em prints e gravações.
- Doca de vidro no centro, só o desenho, com a bandeja original do Windows no canto.
- Peça que deixa o fundo da barra transparente e devolve sozinha, testada fora do Explorer.
