//! Where an app's icon is: the `Icon` key of its desktop file, looked up by
//! the Icon Theme Specification in the user's theme, then hicolor, then
//! pixmaps.

use super::App;
use std::collections::HashMap;
use std::path::PathBuf;

/// The size asked for, in pixels: a 28px tile on a screen at scale 2.
const SIZE: u16 = 48;

/// The file of one icon. `name` is a name for the theme or, as the desktop
/// entry specification allows, an absolute path. Only files the shell can
/// draw count: an XPM is as good as none.
pub fn icon(name: &str, theme: &str) -> Option<PathBuf> {
    let path = match name.starts_with('/') {
        true => Some(PathBuf::from(name)).filter(|path| path.is_file()),
        false => freedesktop_icons::lookup(name).with_size(SIZE).with_theme(theme).with_cache().find(),
    };
    path.filter(|path| matches!(path.extension().and_then(|e| e.to_str()), Some("svg" | "png")))
}

/// The icon file of every app that has one, by the name its desktop file
/// gives. Asks `gsettings` for the theme once; call it where blocking is fine.
pub fn icons(apps: &[App]) -> HashMap<String, PathBuf> {
    let theme = freedesktop_icons::default_theme_gtk().unwrap_or_else(|| "hicolor".into());
    let names = apps.iter().filter_map(|app| app.icon.as_deref());
    names.filter_map(|name| Some((name.to_string(), icon(name, &theme)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = env!("CARGO_MANIFEST_DIR");

    #[test]
    fn a_path_is_the_icon_itself_when_it_can_be_drawn() {
        let cross = format!("{HERE}/../hyprshell/assets/icons/cross.svg");
        assert_eq!(icon(&cross, "hicolor"), Some(PathBuf::from(&cross)));
        assert_eq!(icon(&format!("{HERE}/Cargo.toml"), "hicolor"), None, "not a picture");
        assert_eq!(icon("/nowhere/at/all.png", "hicolor"), None);
    }

    #[test]
    fn a_name_no_theme_has_is_no_icon() {
        assert_eq!(icon("hyprshell-test-no-such-icon", "hicolor"), None);
        let app = App { icon: Some("hyprshell-test-no-such-icon".into()), ..Default::default() };
        assert!(icons(&[app, App::default()]).is_empty());
    }
}
