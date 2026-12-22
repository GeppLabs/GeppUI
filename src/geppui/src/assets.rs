//! Embedded GeppUI assets: Heroicons v2.2.0 24/outline icons with stroke width 1.8
//! (MIT, see docs/legal/heroicons-LICENSE.txt).
use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

macro_rules! icons {
    ($($name:literal => $bytes:expr),* $(,)?) => {
        /// Every embedded icon name.
        pub const ICON_NAMES: &[&str] = &[$($name),*];
        fn icon_bytes(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some($bytes),)*
                _ => None,
            }
        }
    };
}

// Each path is written out, so that what the library embeds can be read from its text.
icons!(
    "adjustments-horizontal" => include_bytes!("../assets/icons/adjustments-horizontal.svg"),
    "archive-box" => include_bytes!("../assets/icons/archive-box.svg"),
    "arrow-down-tray" => include_bytes!("../assets/icons/arrow-down-tray.svg"),
    "arrow-path" => include_bytes!("../assets/icons/arrow-path.svg"),
    "arrows-pointing-in" => include_bytes!("../assets/icons/arrows-pointing-in.svg"),
    "arrows-pointing-out" => include_bytes!("../assets/icons/arrows-pointing-out.svg"),
    "bell" => include_bytes!("../assets/icons/bell.svg"),
    "calendar-days" => include_bytes!("../assets/icons/calendar-days.svg"),
    "chart-bar" => include_bytes!("../assets/icons/chart-bar.svg"),
    "chat-bubble-left-right" => include_bytes!("../assets/icons/chat-bubble-left-right.svg"),
    "check" => include_bytes!("../assets/icons/check.svg"),
    "chevron-down" => include_bytes!("../assets/icons/chevron-down.svg"),
    "chevron-right" => include_bytes!("../assets/icons/chevron-right.svg"),
    "clipboard-document-list" => include_bytes!("../assets/icons/clipboard-document-list.svg"),
    "clipboard-document" => include_bytes!("../assets/icons/clipboard-document.svg"),
    "clock" => include_bytes!("../assets/icons/clock.svg"),
    "code-bracket" => include_bytes!("../assets/icons/code-bracket.svg"),
    "cog-6-tooth" => include_bytes!("../assets/icons/cog-6-tooth.svg"),
    "command-line" => include_bytes!("../assets/icons/command-line.svg"),
    "cube" => include_bytes!("../assets/icons/cube.svg"),
    "document-arrow-down" => include_bytes!("../assets/icons/document-arrow-down.svg"),
    "document-chart-bar" => include_bytes!("../assets/icons/document-chart-bar.svg"),
    "document-duplicate" => include_bytes!("../assets/icons/document-duplicate.svg"),
    "document-magnifying-glass" => include_bytes!("../assets/icons/document-magnifying-glass.svg"),
    "document-plus" => include_bytes!("../assets/icons/document-plus.svg"),
    "document-text" => include_bytes!("../assets/icons/document-text.svg"),
    "document" => include_bytes!("../assets/icons/document.svg"),
    "ellipsis-horizontal" => include_bytes!("../assets/icons/ellipsis-horizontal.svg"),
    "folder-open" => include_bytes!("../assets/icons/folder-open.svg"),
    "folder-plus" => include_bytes!("../assets/icons/folder-plus.svg"),
    "folder" => include_bytes!("../assets/icons/folder.svg"),
    "funnel" => include_bytes!("../assets/icons/funnel.svg"),
    "home" => include_bytes!("../assets/icons/home.svg"),
    "information-circle" => include_bytes!("../assets/icons/information-circle.svg"),
    "link" => include_bytes!("../assets/icons/link.svg"),
    "magnifying-glass" => include_bytes!("../assets/icons/magnifying-glass.svg"),
    "minus" => include_bytes!("../assets/icons/minus.svg"),
    "moon" => include_bytes!("../assets/icons/moon.svg"),
    "pencil-square" => include_bytes!("../assets/icons/pencil-square.svg"),
    "photo" => include_bytes!("../assets/icons/photo.svg"),
    "plus" => include_bytes!("../assets/icons/plus.svg"),
    "queue-list" => include_bytes!("../assets/icons/queue-list.svg"),
    "rectangle-stack" => include_bytes!("../assets/icons/rectangle-stack.svg"),
    "squares-2x2" => include_bytes!("../assets/icons/squares-2x2.svg"),
    "star" => include_bytes!("../assets/icons/star.svg"),
    "stop" => include_bytes!("../assets/icons/stop.svg"),
    "sun" => include_bytes!("../assets/icons/sun.svg"),
    "swatch" => include_bytes!("../assets/icons/swatch.svg"),
    "x-mark" => include_bytes!("../assets/icons/x-mark.svg"),
);

/// Serves `icons/<name>.svg`. Hosts can chain it after their own assets.
#[derive(Clone, Copy, Debug, Default)]
pub struct GeppuiAssets;

impl GeppuiAssets {
    /// The SVG bytes for an `icons/<name>.svg` path, or `None` when no such icon is embedded.
    pub fn get(path: &str) -> Option<&'static [u8]> {
        path.strip_prefix("icons/")
            .and_then(|rest| rest.strip_suffix(".svg"))
            .and_then(icon_bytes)
    }
    /// Every embedded `icons/<name>.svg` path that starts with `prefix`.
    pub fn list(prefix: &str) -> Vec<SharedString> {
        ICON_NAMES
            .iter()
            .map(|name| SharedString::from(format!("icons/{name}.svg")))
            .filter(|path| path.starts_with(prefix))
            .collect()
    }
}

impl AssetSource for GeppuiAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(Cow::Borrowed))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::list(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_stroked_svg() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .trim_end_matches(".svg")
                    .to_string()
            })
            .collect();
        files.sort();
        let mut names: Vec<String> = ICON_NAMES.iter().map(|n| n.to_string()).collect();
        names.sort();
        assert_eq!(files, names);
        for name in ICON_NAMES {
            let svg = std::str::from_utf8(GeppuiAssets::get(&format!("icons/{name}.svg")).unwrap())
                .unwrap();
            assert!(
                svg.starts_with("<svg") && svg.contains("stroke-width=\"1.8\""),
                "{name}"
            );
        }
        assert!(GeppuiAssets::get("icons/missing.svg").is_none());
        assert!(GeppuiAssets::get("other/bell.svg").is_none());
    }

    /// `icons!` holds each name beside its file; nothing else ties the two.
    #[test]
    fn every_icon_embeds_the_file_of_its_name() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
        for name in ICON_NAMES {
            let file = std::fs::read(dir.join(format!("{name}.svg"))).unwrap();
            let embedded = GeppuiAssets::get(&format!("icons/{name}.svg")).unwrap();
            assert!(embedded == file, "{name} embeds another file");
        }
    }
}
