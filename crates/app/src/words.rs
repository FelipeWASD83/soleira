//! What the person reads, in Portuguese and in English.
use crate::style::Style;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Pt,
    En,
}
impl Lang {
    pub fn of(choice: &str) -> Lang {
        match choice {
            "pt" => Lang::Pt,
            "en" => Lang::En,
            // LANG_PORTUGUESE
            _ if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x16 => Lang::Pt,
            _ => Lang::En,
        }
    }
    fn of_two(self, pt: &'static str, en: &'static str) -> &'static str {
        if self == Lang::Pt { pt } else { en }
    }
    pub fn style(self, s: Style) -> &'static str {
        match s {
            Style::Transparent => self.of_two("Transparente", "Transparent"),
            Style::Frosted => self.of_two("Fosco", "Frosted"),
            Style::Color => self.of_two("Cor", "Color"),
            Style::FloatingGlass => self.of_two("Flutuante de vidro", "Floating glass"),
            Style::FloatingFrosted => self.of_two("Flutuante fosco", "Floating frosted"),
            Style::IslandsGlass => self.of_two("Ilhas de vidro", "Glass islands"),
            Style::IslandsFrosted => self.of_two("Ilhas foscas", "Frosted islands"),
        }
    }
    pub fn color(self, i: usize) -> &'static str {
        const NAMES: [(&str, &str); 8] = [("Do Windows", "From Windows"), ("Grafite", "Graphite"), ("Vinho", "Wine"), ("Meia-noite", "Midnight"), ("Oceano", "Ocean"), ("Floresta", "Forest"), ("Ameixa", "Plum"), ("Brasa", "Ember")];
        let (pt, en) = NAMES[i];
        self.of_two(pt, en)
    }
}

macro_rules! words {
    ($($name:ident: $pt:literal, $en:literal;)*) => {
        impl Lang { $(pub fn $name(self) -> &'static str { self.of_two($pt, $en) })* }
    };
}
words! {
    main_monitor: "principal", "main";
    monitor: "Monitor", "Monitor";
    same: "Todos os monitores iguais", "Same on every monitor";
    default: "Voltar ao padrão deste estilo", "Reset this style";
    dressed: "Vestir a barra", "Dress the taskbar";
    give_back: "Devolver a barra do Windows", "Give the Windows taskbar back";
    key_taken: "o atalho Ctrl+Alt+Shift+B já é de outro programa", "another program already uses Ctrl+Alt+Shift+B";
    quit: "Sair", "Quit";
    resting_tip: "Soleira (a barra é a do Windows)", "Soleira (the taskbar is the one of Windows)";
    braked: "A Soleira se desligou", "Soleira turned itself off";
    braked_falls: "O Explorer caiu duas vezes em poucos minutos. A barra do Windows voltou ao normal. Para vestir de novo, use o ícone da Soleira.", "Explorer fell twice in a few minutes. The Windows taskbar is back to normal. To dress it again, use the Soleira icon.";
    braked_new: "Este Windows é novo para a Soleira e o Explorer caiu logo depois de vestir a barra. Ela voltou ao normal. Para tentar de novo, use o ícone da Soleira.", "This build of Windows is new to Soleira and Explorer fell right after the taskbar was dressed. It is back to normal. To try again, use the Soleira icon.";
    strange: "Não reconheci a barra deste Windows", "I do not recognize this taskbar";
    strange_more: "Deixei a barra original como estava, sem meio estilo aplicado.", "I left the original taskbar as it was, with no half style on it.";
    already: "A Soleira já está aberta", "Soleira is already open";
    already_more: "Os estilos ficam no ícone dela, perto do relógio.", "The styles are in its icon, near the clock.";
    other_title: "O TranslucentTB está vestindo a barra", "TranslucentTB is dressing the taskbar";
    other_text: "Dois programas na mesma barra brigam. A Soleira não fecha nem remove o outro: a escolha é sua.", "Two programs on the same taskbar fight. Soleira does not close or remove the other one: the choice is yours.";
    other_again: "Fechei o TranslucentTB, vestir com a Soleira", "I closed TranslucentTB, dress it with Soleira";
    other_leave: "Ficar com o TranslucentTB", "Stay with TranslucentTB";
}
