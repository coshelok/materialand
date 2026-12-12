//! Observe the system palette export by file identity, including atomic replacements.
use super::*;
use std::{collections::BTreeMap, fs, os::unix::fs::MetadataExt};
#[derive(serde::Deserialize)]
struct Export {
    mode: String,
    colors: BTreeMap<String, BTreeMap<String, String>>,
}
#[derive(Default)]
pub struct Palette {
    stamp: Option<(u64, i64, i64, u64)>,
    export: Option<Export>,
    cached: Option<(ThemeSpec, bool, u64, Theme)>,
}
impl Palette {
    pub fn refresh(&mut self, spec: ThemeSpec) -> Option<Theme> {
        let design = crate::config::design();
        let prefs = &design.appearance;
        if prefs.palette_source != "system" {
            return None;
        }
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache")))?;
        self.refresh_file(spec, &prefs.color_mode, &cache.join("dms/dms-colors.json"))
    }

    fn refresh_file(
        &mut self,
        spec: ThemeSpec,
        preference: &str,
        path: &std::path::Path,
    ) -> Option<Theme> {
        let stamp = fs::metadata(path)
            .ok()
            .map(|m| (m.ino(), m.mtime(), m.mtime_nsec(), m.len()));
        if stamp != self.stamp {
            self.stamp = stamp;
            if let Some(export) = fs::read(path)
                .ok()
                .and_then(|data| serde_json::from_slice::<Export>(&data).ok())
                .filter(|e| {
                    matches!(e.mode.as_str(), "light" | "dark")
                        && ["light", "dark"].iter().all(|mode| {
                            e.colors.get(*mode).is_some_and(|m| {
                                ["primary", "on_primary", "surface", "on_surface"]
                                    .iter()
                                    .all(|k| m.contains_key(*k))
                                    && m.iter()
                                        .filter(|(key, _)| valid_role(key))
                                        .all(|(_, v)| parse_role_color(v).is_some())
                            })
                        })
                })
            {
                self.cached = None;
                self.export = Some(export);
            }
        }
        let export = self.export.as_ref()?;
        let mode = if preference == "auto" {
            &export.mode
        } else {
            preference
        };
        let dark = mode == "dark";
        let generation =
            crate::config::DESIGN_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
        if let Some((s, d, g, theme)) = self.cached {
            if (s, d, g) == (spec, dark, generation) {
                return Some(theme);
            }
        }
        let mut theme = if dark { spec.dark() } else { spec.light() };
        theme.apply_roles(export.colors.get(mode)?);
        self.cached = Some((spec, dark, generation, theme));
        Some(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_mode_override_and_incomplete_exports_preserve_material_roles() {
        let path =
            std::env::temp_dir().join(format!("materialand-system-palette-{}", std::process::id()));
        let scheme = |color| serde_json::json!({"primary":color,"on_primary":"#111111","surface":"#333333","on_surface":"#ffffff"});
        let export = serde_json::json!({"mode":"dark","colors":{"dark":scheme("#abcdef"),"light":scheme("#123456")}});
        let mut palette = Palette::default();
        let spec = ThemeSpec::default();
        fs::write(&path, "incomplete").unwrap();
        assert!(palette.refresh_file(spec, "auto", &path).is_none());
        let tmp = path.with_extension("new");
        fs::write(&tmp, export.to_string()).unwrap();
        fs::rename(tmp, &path).unwrap();
        let dark = palette.refresh_file(spec, "auto", &path).unwrap();
        assert!(dark.is_dark);
        assert_eq!(dark.primary, parse_role_color("#abcdef").unwrap());
        let light = palette.refresh_file(spec, "light", &path).unwrap();
        assert!(!light.is_dark);
        assert_eq!(light.primary, parse_role_color("#123456").unwrap());
        fs::write(&path, "{}").unwrap();
        assert_eq!(palette.refresh_file(spec, "auto", &path), Some(dark));
        fs::remove_file(&path).unwrap();
        assert_eq!(palette.refresh_file(spec, "light", &path), Some(light));
    }
}
