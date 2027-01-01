//! Resolve an entire family before swapping the renderer's glyph cache.
use super::*;
use crate::config::Design;
use std::io;

impl Fonts {
    pub fn load() -> io::Result<Self> {
        let design = crate::config::design();
        match Self::for_design(&design) {
            Err(error) if !design.fonts.directory.is_empty() => {
                tracing::warn!(%error, "custom fonts unavailable, loading default faces");
                let mut defaults = (*design).clone();
                defaults.fonts.directory.clear();
                Self::for_design(&defaults)
            }
            result => result,
        }
    }

    pub(crate) fn for_design(d: &Design) -> io::Result<Self> {
        let roots = font_search_roots(&d.fonts.directory);
        let android = d.navigation.mode == "android";
        let google = d.fonts.family == "google_sans" || d.fonts.family == "auto" && android;
        let rounded = d.fonts.symbols == "rounded" || d.fonts.symbols == "auto" && android;
        let custom = (!d.fonts.directory.is_empty()).then(|| roots[0].as_path());
        if let Some(dir) = custom.filter(|dir| !dir.is_dir()) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("font directory not found: {}", dir.display()),
            ));
        }
        Self::resolve(&roots, custom, google, rounded)
    }

    #[cfg(test)]
    pub(super) fn load_from_roots(roots: &[PathBuf]) -> io::Result<Self> {
        Self::resolve(roots, None, false, false)
    }

    pub(super) fn resolve(
        roots: &[PathBuf],
        custom: Option<&Path>,
        google: bool,
        rounded: bool,
    ) -> io::Result<Self> {
        let find = |name: &str| find_file(roots, &[name]);
        // A directory can contain a custom trio or a complete old-style
        // Roboto installation. Never mix in a different family's weight.
        let custom_family = custom.and_then(|root| {
            ["", "GoogleSans-", "Roboto-", "NotoSans-", "Go-"]
                .into_iter()
                .find(|prefix| root.join(format!("{prefix}Regular.ttf")).is_file())
                .map(|prefix| root.join(format!("{prefix}Regular.ttf")))
        });
        let regular_path = custom_family
            .or_else(|| google.then(|| find("GoogleSans-Regular.ttf")).flatten())
            .or_else(|| {
                find_file(
                    roots,
                    &[
                        "Roboto-Regular.ttf",
                        "NotoSans-Regular.ttf",
                        "DejaVuSans.ttf",
                        "LiberationSans-Regular.ttf",
                        "Go-Regular.ttf",
                    ],
                )
            })
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Materialand needs Google Sans, Roboto, Noto Sans or DejaVu Sans",
                )
            })?;
        let regular = load_font(&regular_path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("could not read or parse font {}", regular_path.display()),
            )
        })?;
        let file = regular_path.file_name().unwrap().to_string_lossy();
        let sans = file == "GoogleSans-Regular.ttf";
        let weight = |name: &str| {
            let path = regular_path.with_file_name(file.replace("Regular", name));
            (path != regular_path).then(|| load_font(&path)).flatten()
        };
        let medium = weight("Medium");
        let bold = weight("Bold");
        let clock = sans
            .then(|| find("GoogleSansFlex-Clock.ttf").and_then(|path| load_font(&path)))
            .flatten();
        // Keep the original text coverage for symbols and less common letters.
        // This is a fallback for missing glyphs, never a replacement for a
        // user-selected typeface.
        let fallback = if sans {
            find("Roboto-Regular.ttf").and_then(|path| load_font(&path))
        } else {
            None
        };

        let symbols = "MaterialSymbolsRounded.ttf";
        let legacy = "MaterialIcons-Regular.ttf";
        let order = if rounded {
            [symbols, legacy]
        } else {
            [legacy, symbols]
        };
        let pair = |path: PathBuf| {
            let map = if path.ends_with(symbols) {
                "symbols.codepoints"
            } else {
                "codepoints"
            };
            let codepoints = parse_codepoints(&path.with_file_name(map));
            if codepoints.is_empty() {
                return None;
            }
            let icon_font = load_font(&path)?;
            Some((codepoints, icon_font))
        };
        let installed = custom
            .and_then(|root| order.iter().find_map(|name| pair(root.join(name))))
            .or_else(|| order.iter().find_map(|name| find(name).and_then(pair)));
        let (icon_codepoints, icons) = match installed {
            Some((table, font)) => (table, Some(font)),
            None => (fallback_icons(), None),
        };
        Ok(Self {
            regular,
            medium,
            bold,
            clock,
            fallback,
            icons,
            icon_codepoints,
            pairs: HashMap::new(),
            mask_bytes: 0,
            cache: HashMap::new(),
        })
    }
}
