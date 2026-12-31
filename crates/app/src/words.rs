//! What the person reads, in Portuguese and in English.
use crate::style::Style;
use soleira_shell::art::Kind;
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
    pub fn t(self, pt: &'static str, en: &'static str) -> &'static str {
        self.of_two(pt, en)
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
            Style::DockGlass => self.of_two("Doca de vidro", "Glass dock"),
            Style::DockFrosted => self.of_two("Doca fosca", "Frosted dock"),
        }
    }
    /// The drawings that take the place of the icons of Windows.
    pub fn look(self, name: Option<&str>) -> &'static str {
        let (pt, en) = match name {
            None => ("Do Windows", "From Windows"),
            Some("house") => ("Casinha", "House"),
            Some("rocket") => ("Foguete", "Rocket"),
            Some("planet") => ("Planeta", "Planet"),
            Some("compass") => ("Bússola", "Compass"),
            Some("star") => ("Estrela", "Star"),
            Some("heart") => ("Coração", "Heart"),
            Some("paw") => ("Patinha", "Paw"),
            Some("dots") => ("Bolinhas", "Dots"),
            Some("folder") => ("Pasta azul", "Blue folder"),
            Some("glass") => ("Pasta de vidro", "Glass folder"),
            Some("drawers") => ("Gaveteiro", "Drawers"),
            Some("box") => ("Caixa", "Box"),
            Some("books") => ("Livros", "Books"),
            Some("can") => ("Lata", "Can"),
            Some("campfire") => ("Fogueira", "Campfire"),
            Some("hole") => ("Buraco negro", "Black hole"),
            Some(_) => ("", ""),
        };
        self.of_two(pt, en)
    }
    pub fn look_of(self, k: Kind) -> &'static str {
        match k {
            Kind::Start => self.of_two("Ícone do Iniciar", "Start icon"),
            Kind::Files => self.of_two("Ícone do Explorador", "File Explorer icon"),
            Kind::Trash => self.of_two("Ícone da Lixeira", "Recycle Bin icon"),
        }
    }
    pub fn color(self, i: usize) -> &'static str {
        const NAMES: [(&str, &str); 9] = [("Do papel de parede", "From the wallpaper"), ("Do Windows", "From Windows"), ("Grafite", "Graphite"), ("Vinho", "Wine"), ("Meia-noite", "Midnight"), ("Oceano", "Ocean"), ("Floresta", "Forest"), ("Ameixa", "Plum"), ("Brasa", "Ember")];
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
    tint: "Tinta leve do papel de parede", "Light tint from the wallpaper";
    music: "Cor da capa da música", "Color from the album cover";
    scenes: "Situações", "Situations";
    reacts: "Mudar conforme o que eu faço", "Change with what I do";
    with_window: "Janela maximizada ou encostada", "Window maximized or against it";
    with_panel: "Iniciar, busca ou notificações", "Start, search or notifications";
    by_itself: "Automático", "Automatic";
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
    open_window: "Abrir a Soleira", "Open Soleira";
    pause: "Pausar (volta a barra do Windows)", "Pause (back to the Windows taskbar)";
    my_style: "Meu estilo", "My style";
    key_lost: "Um atalho da Soleira não funcionou", "A Soleira shortcut did not work";
    key_lost_more: "outro programa já usa. Troque na seção Atalhos.", "another program already uses it. Change it in Shortcuts.";
    start: "Iniciar", "Start";
    trash: "Lixeira", "Recycle Bin";
    more: "Mais programas", "More programs";
    recent: "Recentes", "Recent";
    tasks: "Tarefas", "Tasks";
    new_window: "Nova janela", "New window";
    pin: "Fixar na doca", "Pin to the dock";
    unpin: "Soltar da doca", "Unpin from the dock";
    close: "Fechar janela", "Close window";
    close_all: "Fechar todas as janelas", "Close all windows";
    open: "Abrir", "Open";
    empty_trash: "Esvaziar a Lixeira", "Empty the Recycle Bin";
    change_icon: "Trocar o ícone", "Change the icon";
    icons: "Ícones da doca", "Dock icons";
    over_windows: "Por cima das janelas", "Over the windows";
    only_covering: "Só sair se tampar algo", "Only leave when in the way";
    glass_icons: "Ícones de vidro", "Glass icons";
    own_start: "Menu Iniciar da Soleira", "Soleira Start menu";
    hide_itself: "Esconder sozinha", "Hide by itself";
    other_title: "O TranslucentTB está vestindo a barra", "TranslucentTB is dressing the taskbar";
    other_text: "Dois programas na mesma barra brigam. A Soleira não fecha nem remove o outro: a escolha é sua.", "Two programs on the same taskbar fight. Soleira does not close or remove the other one: the choice is yours.";
    other_again: "Fechei o TranslucentTB, vestir com a Soleira", "I closed TranslucentTB, dress it with Soleira";
    other_leave: "Ficar com o TranslucentTB", "Stay with TranslucentTB";
}
