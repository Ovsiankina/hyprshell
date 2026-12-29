//! What the system overlay remembers: `game.toml` next to the config. Which tools
//! are on, where they stand, and the crosshair's look.

use super::Tool;
use crate::config::{Config, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    #[default]
    Cross,
    Circle,
    Dot,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Cross, Shape::Circle, Shape::Dot];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Cross => "cross",
            Shape::Circle => "circle",
            Shape::Dot => "dot",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub shape: Shape,
    /// 0 to 1.
    pub size: f32,
    /// The tools that are switched on. At first not those that lie over others.
    pub on: Vec<Tool>,
    /// The top left corner of each tool that was dragged.
    pub at: BTreeMap<Tool, (f32, f32)>,
}

impl Default for Kept {
    fn default() -> Self {
        Self { shape: Shape::default(), size: 0.4, on: Tool::ALL.into_iter().filter(|t| !matches!(t, Tool::Keys | Tool::Log | Tool::Vitals)).collect(), at: BTreeMap::new() }
    }
}

/// `game.toml` in the folder of the config.
pub fn path() -> PathBuf {
    Config::default_path().with_file_name("game.toml")
}

impl Kept {
    /// The file, or the defaults when it is missing or broken. There is
    /// nothing in it that anybody would miss, so a broken one is overwritten.
    pub fn load(path: &Path) -> Kept {
        let mut kept: Kept = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Kept::default(),
            read => read.map_err(|e| e.to_string()).and_then(|text| toml::from_str(&text).map_err(|e| e.to_string())).unwrap_or_else(|problem| {
                tracing::warn!("{}: {problem}; the system overlay starts as new", path.display());
                Kept::default()
            }),
        };
        kept.size = if kept.size.is_finite() { kept.size.clamp(0.0, 1.0) } else { 0.4 };
        kept.at.retain(|_, (x, y)| x.is_finite() && y.is_finite());
        kept
    }

    /// Blocking; two calls for one path must not overlap.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, &toml::to_string(self).map_err(std::io::Error::other)?)
    }

    pub fn is_on(&self, tool: Tool) -> bool {
        self.on.contains(&tool)
    }

    pub(super) fn flip(&mut self, tool: Tool) {
        match self.on.iter().position(|t| *t == tool) {
            Some(i) => drop(self.on.remove(i)),
            None => self.on.push(tool),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_as_it_was_and_a_broken_file_is_the_default() {
        let dir = std::env::temp_dir().join(format!("hyprshell-game-{}", std::process::id()));
        let file = dir.join("game.toml");
        assert_eq!(Kept::load(&file), Kept::default(), "no file yet");
        let mut kept = Kept { shape: Shape::Dot, size: 0.75, ..Kept::default() };
        kept.flip(Tool::Mixer);
        kept.at.insert(Tool::System, (12.0, 140.5));
        kept.save(&file).unwrap();
        assert_eq!(Kept::load(&file), kept);
        assert!(!kept.is_on(Tool::Mixer) && kept.is_on(Tool::System));

        std::fs::write(&file, "size = nan\n[at]\nmixer = [inf, 0.0]\n").unwrap();
        assert_eq!(Kept::load(&file), Kept::default(), "numbers nobody can draw");
        std::fs::write(&file, "shape = 7").unwrap();
        assert_eq!(Kept::load(&file), Kept::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
