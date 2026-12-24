use crate::models::MemoEntry;

pub struct Exporter;

impl Exporter {
    pub fn to_markdown(day_key: &str, entries: &[MemoEntry], include_raw: bool) -> String {
        let mut out = String::new();
        out.push_str(&format!("# KeyMemo · {day_key}\n\n"));
        if entries.is_empty() {
            out.push_str("_无记录_\n");
            return out;
        }
        for entry in entries {
            let time = entry.local_time_hms();
            let text = if entry.edited_text.trim().is_empty() {
                "(已删除)"
            } else {
                entry.edited_text.as_str()
            };
            let context_label = match entry.window_title.as_deref().map(str::trim) {
                Some(title) if !title.is_empty() && !title.eq_ignore_ascii_case(&entry.app_name) => {
                    format!("{} · {}", entry.app_name, title)
                }
                _ => entry.app_name.clone(),
            };
            out.push_str(&format!("- **{time}** `[{context_label}]` {text}\n"));
            if include_raw && entry.had_edits && entry.raw_text != entry.edited_text {
                out.push_str(&format!("  - 原始敲击: `{}`\n", entry.raw_text));
            }
        }
        out
    }

    pub fn to_jsonl(entries: &[MemoEntry]) -> String {
        let mut out = String::new();
        for entry in entries {
            if let Ok(line) = serde_json::to_string(entry) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }
}
