#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlushedLine {
    pub app_name: String,
    pub app_bundle_id: String,
    pub window_title: Option<String>,
    pub context_url: Option<String>,
    pub reason: String,
    pub raw: String,
    pub edited: String,
    pub had_edits: bool,
}

#[derive(Debug, Default)]
pub struct LineEditor {
    current_app_name: String,
    current_app_bundle_id: String,
    current_window_title: Option<String>,
    current_context_url: Option<String>,
    raw_buffer: String,
    edited_chars: Vec<char>,
    cursor_idx: usize,
    had_edits_in_line: bool,
    select_all_active: bool,
}

impl LineEditor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn edited_string(&self) -> String {
        self.edited_chars.iter().collect()
    }

    pub fn raw_buffer(&self) -> &str {
        &self.raw_buffer
    }

    pub fn last_edited_char(&self) -> Option<char> {
        if self.cursor_idx > 0 && self.cursor_idx <= self.edited_chars.len() {
            Some(self.edited_chars[self.cursor_idx - 1])
        } else {
            self.edited_chars.last().copied()
        }
    }

    pub fn switch_app_if_needed(&mut self, name: &str, bundle_id: &str) -> Option<FlushedLine> {
        self.switch_context_if_needed(name, bundle_id, None, None)
    }

    pub fn switch_context_if_needed(
        &mut self,
        name: &str,
        bundle_id: &str,
        window_title: Option<&str>,
        context_url: Option<&str>,
    ) -> Option<FlushedLine> {
        let app_changed = name != self.current_app_name || bundle_id != self.current_app_bundle_id;
        let title_changed = !app_changed
            && match (&self.current_window_title, window_title) {
                (Some(prev), Some(next)) => prev != next,
                _ => false,
            };

        if app_changed || title_changed {
            let fallback_name = if self.current_app_name.is_empty() {
                name.to_string()
            } else {
                self.current_app_name.clone()
            };
            let fallback_bid = if self.current_app_bundle_id.is_empty() {
                bundle_id.to_string()
            } else {
                self.current_app_bundle_id.clone()
            };
            let reason = if app_changed {
                "app_switch"
            } else {
                "window_switch"
            };
            let flushed = self.flush(reason, &fallback_name, &fallback_bid);
            self.current_app_name = name.to_string();
            self.current_app_bundle_id = bundle_id.to_string();
            self.current_window_title = window_title.map(str::to_string);
            self.current_context_url = context_url.map(str::to_string);
            flushed
        } else {
            if self.current_window_title.is_none() {
                if let Some(t) = window_title {
                    self.current_window_title = Some(t.to_string());
                }
            }
            if let Some(u) = context_url {
                self.current_context_url = Some(u.to_string());
            }
            None
        }
    }

    pub fn insert(&mut self, text: &str) {
        if self.select_all_active {
            self.edited_chars.clear();
            self.cursor_idx = 0;
            self.select_all_active = false;
            self.had_edits_in_line = true;
        }
        self.raw_buffer.push_str(text);
        let chars: Vec<char> = text.chars().collect();
        let safe_idx = self.cursor_idx.min(self.edited_chars.len());
        self.edited_chars
            .splice(safe_idx..safe_idx, chars.iter().copied());
        self.cursor_idx = safe_idx + chars.len();
    }

    pub fn backspace(&mut self, kind: &str) -> (String, &'static str) {
        self.had_edits_in_line = true;
        let mut deleted = String::new();

        if self.select_all_active {
            deleted = self.edited_chars.iter().collect();
            self.edited_chars.clear();
            self.cursor_idx = 0;
            self.select_all_active = false;
        } else if kind == "cmd_backspace" {
            if self.cursor_idx > 0 {
                deleted = self.edited_chars[0..self.cursor_idx].iter().collect();
                self.edited_chars.drain(0..self.cursor_idx);
                self.cursor_idx = 0;
            }
        } else if kind == "opt_backspace" {
            if self.cursor_idx > 0 {
                let mut start = self.cursor_idx - 1;
                while start > 0 && self.edited_chars[start].is_whitespace() {
                    start -= 1;
                }
                while start > 0 && !self.edited_chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                deleted = self.edited_chars[start..self.cursor_idx].iter().collect();
                self.edited_chars.drain(start..self.cursor_idx);
                self.cursor_idx = start;
            }
        } else if kind == "forward_delete" {
            if self.cursor_idx < self.edited_chars.len() {
                deleted.push(self.edited_chars.remove(self.cursor_idx));
            }
        } else if self.cursor_idx > 0 {
            self.cursor_idx -= 1;
            deleted.push(self.edited_chars.remove(self.cursor_idx));
        }

        let marker = match kind {
            "cmd_backspace" => "[⌘⌫]",
            "opt_backspace" => "[⌥⌫]",
            "forward_delete" => "[⌦]",
            _ => "⌫",
        };
        self.raw_buffer.push_str(marker);
        (deleted, marker)
    }

    pub fn move_cursor(&mut self, delta: isize) -> bool {
        self.select_all_active = false;
        let next = (self.cursor_idx as isize + delta)
            .clamp(0, self.edited_chars.len() as isize) as usize;
        if next != self.cursor_idx {
            self.cursor_idx = next;
            self.had_edits_in_line = true;
            true
        } else {
            false
        }
    }

    pub fn reset_cursor_to_end(&mut self) {
        self.select_all_active = false;
        self.cursor_idx = self.edited_chars.len();
    }

    pub fn mark_select_all(&mut self) {
        self.select_all_active = true;
        self.had_edits_in_line = true;
    }

    pub fn append_marker(&mut self, marker: &str) {
        self.had_edits_in_line = true;
        self.raw_buffer.push_str(marker);
    }

    pub fn flush(
        &mut self,
        reason: &str,
        fallback_app_name: &str,
        fallback_bundle_id: &str,
    ) -> Option<FlushedLine> {
        let final_edited = self.edited_string();
        if self.raw_buffer.is_empty() && final_edited.is_empty() {
            return None;
        }
        let app_name = if self.current_app_name.is_empty() {
            fallback_app_name.to_string()
        } else {
            self.current_app_name.clone()
        };
        let app_bundle_id = if self.current_app_bundle_id.is_empty() {
            fallback_bundle_id.to_string()
        } else {
            self.current_app_bundle_id.clone()
        };
        let line = FlushedLine {
            app_name,
            app_bundle_id,
            window_title: self.current_window_title.clone(),
            context_url: self.current_context_url.clone(),
            reason: reason.to_string(),
            raw: std::mem::take(&mut self.raw_buffer),
            edited: final_edited,
            had_edits: self.had_edits_in_line,
        };
        self.edited_chars.clear();
        self.cursor_idx = 0;
        self.had_edits_in_line = false;
        self.select_all_active = false;
        Some(line)
    }
}

fn is_browser_app(app_name: &str, bundle_id: &str) -> bool {
    let bid = bundle_id.to_ascii_lowercase();
    if matches!(
        bid.as_str(),
        "com.google.chrome"
            | "com.apple.safari"
            | "company.thebrowser.browser"
            | "company.thebrowser.dia"
            | "org.mozilla.firefox"
            | "com.microsoft.edgemac"
            | "com.brave.browser"
            | "com.kagi.kagimacos"
            | "app.zen-browser.zen"
    ) {
        return true;
    }
    let name = app_name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "google chrome" | "safari" | "arc" | "firefox" | "microsoft edge" | "brave browser" | "orion" | "dia" | "zen"
    )
}

/// Filters out low-signal noise lines before persisting to the vault:
/// 1. Empty final text with fewer than 4 real drafted characters (e.g. paste-only `[⌘V]`,
///    stray backspaces `⌫`, or undo `[⌘Z]`), while still preserving meaningful unsent drafts.
/// 2. Single ASCII character submits in web browsers (e.g. address-bar autocomplete launches
///    like `x` -> `x.com` or single-key page shortcuts like `l`, `v`).
pub fn is_low_value_noise_line(line: &FlushedLine) -> bool {
    let trimmed = line.edited.trim();
    if trimmed.is_empty() {
        let stripped = line
            .raw
            .replace("[⌘V]", "")
            .replace("[⌘Z]", "")
            .replace("[⌘⇧Z]", "")
            .replace("[⌘X]", "")
            .replace("[⌘⌫]", "")
            .replace("[⌥⌫]", "")
            .replace("[⌦]", "")
            .replace('⌫', "");
        let meaningful_chars = stripped.chars().filter(|c| !c.is_whitespace()).count();
        return meaningful_chars < 4;
    }

    if is_browser_app(&line.app_name, &line.app_bundle_id) {
        let mut chars = trimmed.chars();
        if let (Some(only), None) = (chars.next(), chars.next()) {
            if only.is_ascii() {
                return true;
            }
        }
    }

    false
}
