//! Original desktop-entry artwork decoded on the application catalog worker.
use super::canvas::Surface;
use crate::config::AppEntry;
use std::collections::{HashMap, HashSet};
mod lookup;
mod pixels;
mod svg;
#[derive(Default)]
pub struct AppIcons {
    images: HashMap<String, Surface>,
    symbols: HashMap<String, Surface>,
}
impl AppIcons {
    pub fn load(apps: &[AppEntry]) -> Self {
        let mut resolver = lookup::Resolver::system();
        let mut images = HashMap::new();
        let mut symbols = HashMap::new();
        let mut attempted = HashSet::new();
        // Catalogs can briefly overlap while a new snapshot replaces the old
        // one. Keep the retained raster data in each snapshot bounded.
        let mut remaining = 32 * 1024 * 1024usize;
        let size = (crate::config::design().apps.medallion_radius * 2.0)
            .ceil()
            .clamp(16.0, 256.0) as u32;
        let paths = resolver.paths(size);
        for app in apps {
            if remaining == 0 {
                break;
            }
            if app.icon.is_empty() || !attempted.insert(&app.icon) {
                continue;
            }
            if let Some(image) = paths
                .find(&app.icon)
                // Older desktop files may retain the upstream short name
                // after a distribution switches to a reverse-DNS icon.
                .or_else(|| {
                    let alias = match app.icon.as_str() {
                        "aimp" => "ru.aimp.app",
                        "aimp-ac" => "ru.aimp.app.uac",
                        "aimp-ate" => "ru.aimp.app.ute",
                        _ => return None,
                    };
                    paths.find(alias)
                })
                .and_then(|p| pixels::load(&p, size))
            {
                let Some(next) = remaining.checked_sub(image.pixmap.data().len()) else {
                    break;
                };
                remaining = next;
                images.insert(app.icon.clone(), image);
            }
        }
        // Use the application's own symbolic artwork where provided. Spend
        // only the remaining budget after resolving the full-colour catalog.
        let symbolic = paths.symbolic_apps();
        for key in images.keys() {
            let Some(image) = symbolic.get(key).and_then(|path| pixels::load(path, size)) else {
                continue;
            };
            let Some(next) = remaining.checked_sub(image.pixmap.data().len()) else {
                break;
            };
            remaining = next;
            symbols.insert(key.clone(), image);
        }
        Self { images, symbols }
    }
    pub fn get(&self, name: &str) -> Option<&Surface> {
        self.images.get(name)
    }
    pub fn symbolic(&self, name: &str) -> Option<&Surface> {
        self.symbols.get(name)
    }
}
#[cfg(test)]
mod tests;
