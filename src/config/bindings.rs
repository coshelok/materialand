//! Compositor-owned keyboard bindings.
/// Which key a chord is compared against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingKey {
    /// A printable key, matched on its unmodified character (e.g. `p`).
    Char(char),
    /// The main Return/Enter key.
    Return,
    Tab,
}

/// The action a shell chord performs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingAction {
    Home,
    Launcher,
    Terminal,
    ToggleTheme,
    CloseWindow,
    Overview,
    Shade,
}

pub fn binding_for(logo: bool, key: BindingKey) -> Option<BindingAction> {
    if !logo {
        return None;
    }
    let design = super::design();
    let mut buf = [0; 4];
    let value = match key {
        BindingKey::Char(c) => c.encode_utf8(&mut buf),
        BindingKey::Return => "Return",
        BindingKey::Tab => "Tab",
    };
    let (name, _) = design.shortcuts.iter().find(|(_, v)| v.as_str() == value)?;
    match name.as_str() {
        "home" => Some(BindingAction::Home),
        "launcher" => Some(BindingAction::Launcher),
        "shade" => Some(BindingAction::Shade),
        "overview" => Some(BindingAction::Overview),
        "terminal" => Some(BindingAction::Terminal),
        "theme" => Some(BindingAction::ToggleTheme),
        "close" => Some(BindingAction::CloseWindow),
        _ => None,
    }
}
