use crate::candidate::CandidateSnapshot;
use pinyin::ToPinyinMulti;
use std::collections::HashSet;

/// Pure-Rust cross-platform Pinyin syllable coverage matcher (replaces macOS CFStringTransform).
/// Supports multi-pronunciation Hanzi (heteronyms like 行 -> xing/hang, 重 -> zhong/chong)
/// as well as mixed ASCII words.
pub struct PinyinMatcher;

impl PinyinMatcher {
    /// Returns a sequence of syllable groups for `text`.
    /// Each element is the list of possible lowercase ASCII readings for that unit
    /// (e.g. "我要" -> `[["wo"], ["yao"]]`, "银行" -> `[["yin"], ["xing", "hang", ...]]`).
    pub fn syllable_groups(text: &str) -> Vec<Vec<String>> {
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut ascii_buf = String::new();

        let flush_ascii = |buf: &mut String, out: &mut Vec<Vec<String>>| {
            if !buf.is_empty() {
                out.push(vec![buf.to_ascii_lowercase()]);
                buf.clear();
            }
        };

        for ch in text.chars() {
            if ch.is_ascii_alphanumeric() {
                ascii_buf.push(ch);
            } else {
                flush_ascii(&mut ascii_buf, &mut groups);
                if let Some(multi) = ch.to_pinyin_multi() {
                    let mut readings: Vec<String> = Vec::new();
                    for py in multi {
                        let plain = py.plain().to_ascii_lowercase();
                        if !plain.is_empty() && !readings.contains(&plain) {
                            readings.push(plain);
                        }
                    }
                    if !readings.is_empty() {
                        groups.push(readings);
                    }
                }
            }
        }
        flush_ascii(&mut ascii_buf, &mut groups);
        groups
    }

    /// Checks whether `raw_pinyin` can be plausibly consumed by the syllables of `candidate_text`
    /// in order, requiring EVERY syllable unit of `candidate_text` to consume at least 1 character.
    /// This prevents extra untyped syllables from falsely matching (e.g. "我要的" will NOT match "woyao").
    pub fn covers(candidate_text: &str, raw_pinyin: &str) -> bool {
        let raw: Vec<u8> = raw_pinyin
            .bytes()
            .filter(|b| b.is_ascii_alphabetic())
            .map(|b| b.to_ascii_lowercase())
            .collect();
        if raw.is_empty() {
            return true;
        }
        let groups = Self::syllable_groups(candidate_text);
        if groups.is_empty() {
            // Pure emoji / kaomoji / symbol candidates (e.g. "✅", "👀", "(ο´･д･)??") have no
            // phonetic syllables and MUST NOT falsely satisfy pinyin coverage checks.
            return false;
        }

        let n = raw.len();
        let mut reachable: HashSet<usize> = HashSet::new();
        reachable.insert(0);

        for options in &groups {
            let mut next_reach: HashSet<usize> = HashSet::new();
            for &pos in &reachable {
                if pos >= n {
                    continue;
                }
                for opt in options {
                    let s = opt.as_bytes();
                    let mut k = 0usize;
                    while k < s.len() && pos + k < n && raw[pos + k] == s[k] {
                        k += 1;
                        next_reach.insert(pos + k);
                    }
                }
            }
            reachable = next_reach;
            if reachable.is_empty() {
                break;
            }
        }

        reachable.contains(&n)
    }

    /// Recovers the true intended candidate from recent snapshots when a <30ms rollover commit
    /// bypassed Accessibility painting.
    pub fn recover_from_history(
        stale_text: &str,
        raw_pinyin: &str,
        recent_snapshots: &[CandidateSnapshot],
    ) -> Option<String> {
        if Self::covers(stale_text, raw_pinyin) {
            return None;
        }
        let stale_first = stale_text.chars().next();
        let mut fallback: Option<String> = None;

        for snap in recent_snapshots.iter().rev() {
            for item in &snap.items {
                if item.text == stale_text {
                    continue;
                }
                if Self::covers(&item.text, raw_pinyin) {
                    if let Some(sf) = stale_first {
                        if item.text.chars().next() == Some(sf) {
                            return Some(item.text.clone());
                        }
                    }
                    if fallback.is_none() {
                        fallback = Some(item.text.clone());
                    }
                }
            }
        }
        fallback
    }
}
