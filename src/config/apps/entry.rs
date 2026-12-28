//! Resolve localized desktop metadata before publishing an application catalog.
use super::*;
use std::{collections::HashMap, io::Read, os::unix::fs::OpenOptionsExt};

/// Desktop file keys omit the codeset. Country wins over modifier if the
/// complete language_COUNTRY@modifier translation is missing.
pub(super) fn locale_keys(locale: &str) -> Vec<String> {
    let (base, modifier) = locale.split_once('@').unwrap_or((locale, ""));
    let region = base.split('.').next().unwrap();
    let language = region.split('_').next().unwrap();
    if matches!(language, "" | "C" | "POSIX") {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for tag in [region, language] {
        if !modifier.is_empty() {
            keys.push(format!("{tag}@{modifier}"));
        }
        keys.push(tag.to_owned());
        if region == language {
            break;
        }
    }
    keys
}

#[derive(Default)]
struct Group<'a>(HashMap<&'a str, &'a str>);

impl<'a> Group<'a> {
    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied()
    }

    fn localized(&self, key: &str, languages: &[String]) -> Option<&'a str> {
        languages
            .iter()
            .find_map(|lang| {
                self.get(&format!("{key}[{lang}]"))
                    .filter(|v| !v.is_empty())
            })
            .or_else(|| self.get(key))
    }

    fn name(&self, languages: &[String]) -> Option<String> {
        self.get("Name").filter(|value| !value.is_empty())?;
        Some(unescape(self.localized("Name", languages)?))
    }

    fn enabled(&self, key: &str) -> bool {
        self.get(key)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }

    fn visible(&self) -> bool {
        // The socket sets XDG_CURRENT_DESKTOP after startup. A nested session
        // also inherits the parent's desktop until then.
        let matches = |list: &str| list.split(';').any(|v| v.trim() == "Materialand");
        !self.enabled("NoDisplay")
            && !self.enabled("Hidden")
            && self.get("OnlyShowIn").is_none_or(matches)
            && !self.get("NotShowIn").is_some_and(matches)
            && self.get("Type").is_none_or(|v| v == "Application")
            && self.get("TryExec").is_none_or(executable_available)
    }

    fn search_terms(
        &self,
        languages: &[String],
        name: &str,
        id: &str,
        program: &str,
    ) -> std::sync::Arc<[String]> {
        // Keep the original name searchable even for a translated entry. Use
        // the program basename only. Arguments may contain private data.
        let mut terms = Vec::new();
        if let Some(original) = self.get("Name").map(unescape).filter(|v| v != name) {
            terms.push(original);
        }
        if let Some(generic) = self.localized("GenericName", languages) {
            terms.push(unescape(generic));
        }
        if let Some(keywords) = self.localized("Keywords", languages) {
            let mut escaped = false;
            let separator = |c: char| {
                let split = !escaped && c == ';';
                escaped = !escaped && c == '\\';
                split
            };
            terms.extend(
                keywords
                    .split(separator)
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(unescape),
            );
        }
        terms.push(id.trim_end_matches(".desktop").to_owned());
        if let Some(binary) = Path::new(program).file_name().and_then(|s| s.to_str()) {
            if !matches!(binary, "env" | "sh" | "bash" | "flatpak" | "snap") {
                terms.push(binary.to_owned());
            }
        }
        terms.into()
    }
}

fn unescape(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(c @ ('\\' | ';')) => out.push(c),
            Some(c) => {
                out.push('\\');
                out.push(c);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub(super) fn read_entry(path: &Path, id: &str, languages: &[String]) -> Option<AppEntry> {
    // Limit both advertised and actual size. A file can grow or be replaced
    // between directory enumeration and open, even with live watches.
    const MAX_BYTES: u64 = 1024 * 1024;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return None;
    }
    let mut text = String::new();
    if file.take(MAX_BYTES + 1).read_to_string(&mut text).ok()? as u64 > MAX_BYTES
        || text.contains('\0')
    {
        return None;
    }
    parse_entry(&text, path, id, languages)
}

fn parse_entry(text: &str, path: &Path, id: &str, languages: &[String]) -> Option<AppEntry> {
    let mut entry = Group::default();
    let mut groups = HashMap::<&str, Group>::new();
    let mut current = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            current = if line == "[Desktop Entry]" {
                Some(&mut entry)
            } else {
                line.strip_prefix("[Desktop Action ")
                    .and_then(|id| id.strip_suffix(']'))
                    .map(|id| groups.entry(id).or_default())
            };
        } else if let (Some(group), Some((key, value))) =
            (current.as_deref_mut(), line.split_once('='))
        {
            group.0.entry(key.trim()).or_insert(value.trim());
        }
    }
    if !entry.visible() {
        return None;
    }
    let name = entry.name(languages)?;
    let icon = entry.get("Icon").unwrap_or_default();
    let exec = entry.get("Exec")?;
    let mut bytes = MAX_FIELD_BYTES;
    let command = split_exec(exec, &name, icon, Some(path), &mut bytes)?;
    let search_terms = entry.search_terms(languages, &name, id, command.first()?);
    // Only actions declared by the main group, in the declared order.
    let actions = entry
        .get("Actions")
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter_map(|id| {
            let group = groups.remove(id)?;
            let args = split_exec(
                group.get("Exec")?,
                &name,
                group.get("Icon").unwrap_or(icon),
                Some(path),
                &mut bytes,
            )?;
            Some(DesktopAction {
                name: group.name(languages)?,
                args,
            })
        })
        .collect();
    Some(AppEntry {
        name,
        exec: exec.to_owned(),
        icon: icon.to_owned(),
        terminal: entry.enabled("Terminal"),
        actions,
        search_terms,
        desktop_id: Some(id.to_owned()),
        desktop_file: Some(path.to_path_buf()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(text: &str, locale: &str) -> Option<AppEntry> {
        parse_entry(
            text,
            Path::new("/applications/notes.desktop"),
            "notes.desktop",
            &locale_keys(locale),
        )
    }

    #[test]
    fn locale_order_omits_codeset_and_handles_country_and_modifier() {
        assert_eq!(
            locale_keys("sr_RS.UTF-8@latin"),
            ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
        );
        assert_eq!(locale_keys("sr@latin"), ["sr@latin", "sr"]);
        assert_eq!(locale_keys("ru_RU.UTF-8"), ["ru_RU", "ru"]);
        assert!(locale_keys("C.UTF-8").is_empty());
        assert!(locale_keys("POSIX").is_empty());
        let text = "[Desktop Entry]\nName[sr]=language\nName[sr@latin]=modifier\nName[sr_RS]=country\nName=default\nExec=notes";
        assert_eq!(parse(text, "sr_RS@latin").unwrap().name, "country");
        assert_eq!(parse(text, "sr_BA@latin").unwrap().name, "modifier");
        assert_eq!(parse(text, "sr_BA").unwrap().name, "language");
        assert_eq!(parse(text, "C").unwrap().name, "default");
    }

    #[test]
    fn localizes_app_and_action_independently_without_changing_id_or_leaking_args() {
        let text = r#"[Desktop Entry]
Name=My Notes
Name[ru_RU]=Записная\sкнижка
Name[ru]=Заметки
GenericName=Editor
GenericName[ru]=Редактор
Keywords[ru]=текст;заметки;слово\;слово;
Exec=/opt/bin/scribe --secret %c %k
Actions=new;
[Desktop Action new]
Name[ru]=Новая запись
Name=New note
Exec=scribe --new %c
"#;
        let ru = parse(text, "ru_RU.UTF-8").unwrap();
        assert_eq!(ru.name, "Записная книжка");
        assert_eq!(ru.identity(), parse(text, "C").unwrap().identity());
        assert_eq!(
            ru.command(),
            [
                "/opt/bin/scribe",
                "--secret",
                "Записная книжка",
                "/applications/notes.desktop"
            ]
        );
        assert_eq!(ru.actions[0].name, "Новая запись");
        assert_eq!(ru.actions[0].args, ["scribe", "--new", "Записная книжка"]);
        assert_eq!(
            &*ru.search_terms,
            [
                "My Notes",
                "Редактор",
                "текст",
                "заметки",
                "слово;слово",
                "notes",
                "scribe"
            ]
        );
    }

    #[test]
    fn expansion_budget_is_shared_with_declared_actions() {
        let header = format!("[Desktop Entry]\nName={}\n", "a".repeat(1024));
        let repeats = "%c".repeat(600);
        assert!(parse(&format!("{header}Exec=notes {repeats}{repeats}"), "C").is_none());
        let text = format!("{header}Exec=notes {repeats}\nActions=huge;\n[Desktop Action huge]\nName=Huge\nExec=notes {repeats}");
        assert!(parse(&text, "C").unwrap().actions.is_empty());
    }

    #[test]
    fn visibility_uses_materialand_session_and_keeps_existing_filters() {
        let visible = |extra: &str| {
            parse(
                &format!("[Desktop Entry]\nName=Notes\nExec=notes\n{extra}"),
                "C",
            )
            .is_some()
        };
        assert!(visible("Type=Application\nOnlyShowIn=GNOME;Materialand;"));
        assert!(visible("NotShowIn=KDE;GNOME;"));
        assert!(visible(&format!(
            "TryExec={}",
            std::env::current_exe().unwrap().display()
        )));
        for hidden in [
            "NoDisplay=true",
            "Hidden=true",
            "Type=Link",
            "OnlyShowIn=GNOME;",
            "OnlyShowIn=MaterialandExtra;",
            "NotShowIn=Materialand;GNOME;",
            "TryExec=/does-not-exist/materialand-test",
            "OnlyShowIn=Materialand;\nHidden=true",
        ] {
            assert!(!visible(hidden), "{hidden}");
        }
    }
}
