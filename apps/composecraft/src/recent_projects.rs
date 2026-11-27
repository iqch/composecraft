use std::path::{Path, PathBuf};

const LIMIT: usize = 4;

#[derive(Default)]
pub(crate) struct RecentProjects {
    entries: Vec<String>,
    storage: Option<PathBuf>,
}

impl RecentProjects {
    pub(crate) fn load() -> Self {
        let storage = storage_path();
        let entries = storage.as_ref().and_then(|path| std::fs::read(path).ok()).and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok()).unwrap_or_default();
        let mut recent = Self { entries: Vec::new(), storage };
        for entry in entries.into_iter().rev() { recent.push_entry(entry); }
        recent
    }

    pub(crate) fn entries(&self) -> &[String] {
        &self.entries
    }

    pub(crate) fn record(&mut self, path: &Path) {
        if let Ok(absolute) = std::fs::canonicalize(path) {
            self.push_entry(absolute.to_string_lossy().into_owned());
            self.persist();
        }
    }

    pub(crate) fn remove(&mut self, path: &str) {
        self.entries.retain(|entry| !entry.eq_ignore_ascii_case(path));
        self.persist();
    }

    fn push_entry(&mut self, entry: String) {
        if entry.trim().is_empty() { return; }
        self.entries.retain(|previous| !previous.eq_ignore_ascii_case(&entry));
        self.entries.insert(0, entry);
        self.entries.truncate(LIMIT);
    }

    fn persist(&self) {
        let Some(path) = &self.storage else { return };
        let Some(folder) = path.parent() else { return };
        if std::fs::create_dir_all(folder).is_err() { return; }
        if let Ok(serialized) = serde_json::to_vec_pretty(&self.entries) {
            let _ = std::fs::write(path, serialized);
        }
    }
}

fn storage_path() -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("APPDATA")) {
        return Some(PathBuf::from(root).join("ComposeCraft").join("recent-projects.json"));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".composecraft").join("recent-projects.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_recent_is_first_and_list_is_bounded() {
        let mut list = RecentProjects::default();
        for index in 0..6 { list.push_entry(format!("C:/scene-{index}.json")); }
        assert_eq!(list.entries().len(), LIMIT);
        assert_eq!(list.entries()[0], "C:/scene-5.json");
        list.push_entry("c:/SCENE-3.json".into());
        assert_eq!(list.entries().len(), LIMIT);
        assert_eq!(list.entries()[0], "c:/SCENE-3.json");
        assert_eq!(list.entries().iter().filter(|path| path.to_ascii_lowercase().contains("scene-3")).count(), 1);
    }
}
