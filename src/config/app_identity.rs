//! Stable desktop identities and conservative matching of Wayland app IDs.
use super::{AppEntry, Path};
impl AppEntry {
    fn file_id(&self) -> Option<&str> {
        self.desktop_id
            .as_deref()
            .or_else(|| self.desktop_file.as_ref()?.file_name()?.to_str())
    }
    pub(crate) fn desktop_app_id(&self) -> Option<&str> {
        self.file_id().map(|id| id.trim_end_matches(".desktop"))
    }
    pub fn identity(&self) -> String {
        self.file_id()
            .map(|id| format!("desktop:{id}"))
            .unwrap_or_else(|| format!("exec:{}", self.exec))
    }
    pub fn matches_app_id(&self, app_id: &str) -> bool {
        if app_id.is_empty() {
            return false;
        }
        let want = app_id.trim_end_matches(".desktop").to_lowercase();
        if self.matches_desktop_id(app_id) {
            return true;
        }
        let command = self.command();
        let program = command
            .first()
            .and_then(|s| Path::new(s).file_name())
            .map(|s| s.to_string_lossy().to_lowercase());
        self.name.to_lowercase() == want
            || program
                .as_deref()
                .is_some_and(|p| p == want || want.rsplit('.').next() == Some(p))
    }

    pub(crate) fn matches_desktop_id(&self, app_id: &str) -> bool {
        let want = app_id.trim_end_matches(".desktop").to_lowercase();
        !want.is_empty()
            && self
                .desktop_app_id()
                .is_some_and(|id| id.to_lowercase() == want)
    }
}
