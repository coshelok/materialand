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
}
impl AppIcons {
    pub fn load(apps: &[AppEntry]) -> Self {
        let mut resolver = lookup::Resolver::system();
        let mut images = HashMap::new();
        let mut attempted = HashSet::new();
        // Catalogs can briefly overlap while a new snapshot replaces the old
        // one. Keep the retained raster data in each snapshot bounded.
        let mut remaining = 32 * 1024 * 1024usize;
        let size = (crate::config::design().apps.medallion_radius * 2.0)
            .ceil()
            .clamp(16.0, 256.0) as u32;
        for app in apps {
            if remaining == 0 {
                break;
            }
            if app.icon.is_empty() || !attempted.insert(&app.icon) {
                continue;
            }
            if let Some(image) = resolver
                .find(&app.icon, size)
                // Older desktop files may retain the upstream short name
                // after a distribution switches to a reverse-DNS icon.
                .or_else(|| {
                    let alias = match app.icon.as_str() {
                        "aimp" => "ru.aimp.app",
                        "aimp-ac" => "ru.aimp.app.uac",
                        "aimp-ate" => "ru.aimp.app.ute",
                        _ => return None,
                    };
                    resolver.find(alias, size)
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
        Self { images }
    }
    pub fn get(&self, name: &str) -> Option<&Surface> {
        self.images.get(name)
    }
}
#[cfg(test)]
mod tests;
