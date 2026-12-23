use crate::candidate::{CandidateParser, CandidateSnapshot, RawAxNode, Rect};

/// Pluggable IME candidate-bar adapter trait so KeyMemo is not hard-coupled to a single IME.
/// Community contributors can implement adapters for Apple Pinyin, Squirrel/Rime, Sogou, etc.
pub trait ImeCandidateAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    /// macOS bundle identifier (or platform process name) owning the candidate window.
    fn process_bundle_id(&self) -> &'static str;
    /// Returns true when the OS keyboard input source ID belongs to this IME.
    fn matches_input_source(&self, input_source_id: &str) -> bool;
    /// Parses a candidate window's accessibility nodes into a `CandidateSnapshot`.
    fn parse_window(
        &self,
        window_frame: Rect,
        nodes: &[RawAxNode],
        timestamp: f64,
    ) -> Option<CandidateSnapshot>;
}

/// WeType (微信输入法) macOS candidate bar adapter.
pub struct WeTypeAdapter;

impl ImeCandidateAdapter for WeTypeAdapter {
    fn id(&self) -> &'static str {
        "wetype"
    }

    fn process_bundle_id(&self) -> &'static str {
        "com.tencent.inputmethod.wetype"
    }

    fn matches_input_source(&self, input_source_id: &str) -> bool {
        input_source_id.to_ascii_lowercase().contains("wetype")
    }

    fn parse_window(
        &self,
        window_frame: Rect,
        nodes: &[RawAxNode],
        timestamp: f64,
    ) -> Option<CandidateSnapshot> {
        CandidateParser::parse(window_frame, nodes, timestamp)
    }
}

pub struct ImeAdapterRegistry {
    adapters: Vec<Box<dyn ImeCandidateAdapter>>,
}

impl Default for ImeAdapterRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ImeAdapterRegistry {
    pub fn new() -> Self {
        Self {
            adapters: vec![Box::new(WeTypeAdapter)],
        }
    }

    pub fn register(&mut self, adapter: Box<dyn ImeCandidateAdapter>) {
        self.adapters.push(adapter);
    }

    pub fn match_input_source(&self, input_source_id: &str) -> Option<&dyn ImeCandidateAdapter> {
        self.adapters
            .iter()
            .find(|a| a.matches_input_source(input_source_id))
            .map(|a| a.as_ref())
    }

    pub fn adapters(&self) -> &[Box<dyn ImeCandidateAdapter>] {
        &self.adapters
    }
}
