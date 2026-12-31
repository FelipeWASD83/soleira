//! What a few letters may mean: programs first, then the pages of Settings. The order is the one a person expects: the name
//! that begins with it, a word that begins with it, the first letters of each word, and only then something in the middle.
use crate::words::Lang;
use soleira_shell::programs::plain;

/// How good a name is for what was written, or nothing. Less is better.
pub fn rank(wanted: &str, name: &str) -> Option<u32> {
    let (w, n) = (plain(wanted.trim()), plain(name));
    if w.is_empty() {
        return None;
    }
    let words = || n.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty());
    if n == w {
        return Some(0);
    }
    if n.starts_with(&w) {
        return Some(1);
    }
    // each word that was written begins a word of the name, in any order
    if w.split_whitespace().all(|p| words().any(|x| x.starts_with(p))) {
        return Some(2);
    }
    let first: String = words().filter_map(|x| x.chars().next()).collect();
    if w.len() > 1 && first.starts_with(&w) {
        return Some(3);
    }
    // names written together, as in "After Effects" for "aftereffects"
    let tight = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let t = tight(&w);
    if !t.is_empty() && tight(&n).starts_with(&t) {
        return Some(4);
    }
    (w.len() > 1 && n.contains(&w)).then_some(5)
}

pub struct Page {
    pub pt: &'static str,
    pub en: &'static str,
    /// other words people use for it
    pub more: &'static str,
    pub uri: &'static str,
    pub glyph: &'static str,
}
impl Page {
    pub fn name(&self, l: Lang) -> &'static str {
        l.t(self.pt, self.en)
    }
    pub fn rank(&self, wanted: &str, l: Lang) -> Option<u32> {
        let other = self.more.split(',').filter_map(|m| rank(wanted, m)).min().map(|r| r + 2);
        [rank(wanted, self.name(l)), other].into_iter().flatten().min()
    }
}
const fn p(pt: &'static str, en: &'static str, more: &'static str, uri: &'static str, glyph: &'static str) -> Page {
    Page { pt, en, more, uri, glyph }
}
pub const PAGES: [Page; 34] = [
    p("Configurações", "Settings", "ajustes,opções,control panel", "ms-settings:", "\u{e713}"),
    p("Tela", "Display", "monitor,resolução,brilho,escala,hdr,resolution,brightness,scale,hertz", "ms-settings:display", "\u{e7f4}"),
    p("Luz noturna", "Night light", "night,azul,blue", "ms-settings:nightlight", "\u{e708}"),
    p("Som", "Sound", "áudio,volume,microfone,alto-falante,audio,microphone,speaker", "ms-settings:sound", "\u{e767}"),
    p("Volume de cada programa", "Volume mixer", "mixer,som,sound", "ms-settings:apps-volume", "\u{e9e9}"),
    p("Notificações", "Notifications", "avisos,alerts", "ms-settings:notifications", "\u{ea8f}"),
    p("Energia", "Power", "bateria,suspender,sleep,battery", "ms-settings:powersleep", "\u{e7e8}"),
    p("Armazenamento", "Storage", "disco,espaço,disk,space", "ms-settings:storagesense", "\u{eda2}"),
    p("Várias janelas", "Multitasking", "encaixar,snap,alt tab,multitarefa", "ms-settings:multitasking", "\u{e7c4}"),
    p("Sobre este computador", "About this PC", "versão,processador,memória,version,system,sistema", "ms-settings:about", "\u{e946}"),
    p("Bluetooth e dispositivos", "Bluetooth and devices", "fone,controle,headphones", "ms-settings:bluetooth", "\u{e702}"),
    p("Impressoras", "Printers", "imprimir,scanner,print", "ms-settings:printers", "\u{e749}"),
    p("Mouse", "Mouse", "ponteiro,cursor,pointer", "ms-settings:mousetouchpad", "\u{e962}"),
    p("Wi-Fi", "Wi-Fi", "rede,internet,network", "ms-settings:network-wifi", "\u{e701}"),
    p("Rede e internet", "Network and internet", "cabo,ethernet,ip,dns", "ms-settings:network-status", "\u{e968}"),
    p("VPN", "VPN", "rede,network", "ms-settings:network-vpn", "\u{e705}"),
    p("Papel de parede", "Background", "fundo,área de trabalho,wallpaper,desktop", "ms-settings:personalization-background", "\u{e91b}"),
    p("Cores", "Colors", "tema escuro,modo escuro,dark mode,accent,destaque", "ms-settings:colors", "\u{e790}"),
    p("Temas", "Themes", "aparência,look", "ms-settings:themes", "\u{e771}"),
    p("Tela de bloqueio", "Lock screen", "bloquear,lock", "ms-settings:lockscreen", "\u{ee3f}"),
    p("Barra de tarefas", "Taskbar", "relógio,clock,bandeja,tray", "ms-settings:taskbar", "\u{e90e}"),
    p("Fontes", "Fonts", "letra,letter", "ms-settings:fonts", "\u{e8d2}"),
    p("Aplicativos instalados", "Installed apps", "desinstalar,remover,programas,uninstall,remove", "ms-settings:appsfeatures", "\u{e71d}"),
    p("Aplicativos padrão", "Default apps", "navegador,abrir com,browser", "ms-settings:defaultapps", "\u{e7b8}"),
    p("Abrir com o Windows", "Startup apps", "inicialização,inicializar,startup", "ms-settings:startupapps", "\u{e7b5}"),
    p("Sua conta", "Your account", "perfil,foto,profile,picture", "ms-settings:yourinfo", "\u{e77b}"),
    p("Entrar no Windows", "Sign-in options", "senha,pin,digital,password,hello", "ms-settings:signinoptions", "\u{e8d7}"),
    p("Data e hora", "Date and time", "fuso,relógio,clock,time zone", "ms-settings:dateandtime", "\u{e787}"),
    p("Idioma e teclado", "Language and keyboard", "região,region,layout", "ms-settings:regionlanguage", "\u{f2b7}"),
    p("Jogos", "Gaming", "game bar,modo de jogo,game mode", "ms-settings:gaming-gamebar", "\u{e7fc}"),
    p("Acessibilidade", "Accessibility", "contraste,lupa,contrast,magnifier", "ms-settings:easeofaccess", "\u{e776}"),
    p("Privacidade", "Privacy", "permissões,câmera,permissions,camera", "ms-settings:privacy", "\u{e72e}"),
    p("Windows Update", "Windows Update", "atualização,atualizar,update", "ms-settings:windowsupdate", "\u{e777}"),
    p("Área de transferência", "Clipboard", "copiar,colar,copy,paste", "ms-settings:clipboard", "\u{e77f}"),
];

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn the_better_name_comes_first() {
        let of = |w: &str, n: &str| rank(w, n);
        assert_eq!(of("note", "Note"), Some(0));
        assert!(of("blo", "Bloco de Notas") < of("notas", "Bloco de Notas"));
        assert!(of("notas", "Bloco de Notas") < of("bdn", "Bloco de Notas"));
        assert!(of("vsc", "Visual Studio Code") < of("ual", "Visual Studio Code"));
        assert_eq!(of("code vis", "Visual Studio Code"), Some(2));
        assert_eq!(of("aftereff", "Adobe After Effects"), None);
        assert_eq!(of("configuracoes", "Configurações"), Some(0));
        assert_eq!((of("", "x"), of("  ", "x"), of("z", "Bloco")), (None, None, None));
    }

    #[test]
    fn settings_are_found_by_what_people_call_them() {
        for (w, uri) in [("brilho", "ms-settings:display"), ("senha", "ms-settings:signinoptions"), ("modo escuro", "ms-settings:colors")] {
            let best = PAGES.iter().filter_map(|p| Some((p.rank(w, Lang::Pt)?, p.uri))).min().unwrap();
            assert_eq!(best.1, uri);
        }
    }
}
