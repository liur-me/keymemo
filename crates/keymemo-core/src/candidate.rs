use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn min_x(&self) -> f64 {
        self.x
    }

    pub fn max_x(&self) -> f64 {
        self.x + self.width
    }

    pub fn min_y(&self) -> f64 {
        self.y
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }

    pub fn union(&self, other: Rect) -> Rect {
        let min_x = self.min_x().min(other.min_x());
        let min_y = self.min_y().min(other.min_y());
        let max_x = self.max_x().max(other.max_x());
        let max_y = self.max_y().max(other.max_y());
        Rect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub fn inset_by(&self, dx: f64, dy: f64) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width - 2.0 * dx,
            height: self.height - 2.0 * dy,
        }
    }

    pub fn contains(&self, pt: Point) -> bool {
        pt.x >= self.min_x()
            && pt.x <= self.max_x()
            && pt.y >= self.min_y()
            && pt.y <= self.max_y()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateItem {
    pub index: usize,
    pub text: String,
    pub frame: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandidateSnapshot {
    pub timestamp: f64,
    pub window_frame: Rect,
    pub items: Vec<CandidateItem>,
}

impl CandidateSnapshot {
    pub fn text_for_index(&self, idx: usize) -> Option<&str> {
        self.items
            .iter()
            .find(|item| item.index == idx)
            .map(|item| item.text.as_str())
    }

    pub fn summary(&self) -> String {
        self.items
            .iter()
            .map(|item| format!("{}:{}", item.index, item.text))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawAxNode {
    pub role: String,
    pub description: String,
    pub value: String,
    pub frame: Rect,
}

pub struct CandidateParser;

impl CandidateParser {
    pub fn parse(
        window_frame: Rect,
        nodes: &[RawAxNode],
        timestamp: f64,
    ) -> Option<CandidateSnapshot> {
        if window_frame.width <= 20.0 || window_frame.height <= 10.0 || nodes.is_empty() {
            return None;
        }

        let mut right_limit = window_frame.max_x();
        let mut text_nodes: Vec<&RawAxNode> = Vec::new();

        for n in nodes {
            if n.role == "AXButton" || n.role == "AXImage" {
                if !n.description.contains("emoji")
                    && n.frame.min_x() > window_frame.min_x() + window_frame.width * 0.55
                    && n.frame.width >= 16.0
                {
                    right_limit = right_limit.min(n.frame.min_x());
                }
            } else if n.role == "AXStaticText" && !n.value.is_empty() {
                text_nodes.push(n);
            }
        }

        let mut items: Vec<CandidateItem> = Vec::new();
        let mut i = 0usize;
        let mut expected_index = 1usize;
        let mut prev_text_x = -1e9_f64;
        let mut prev_index_y = -1e9_f64;

        while i + 1 < text_nodes.len() {
            let cur = text_nodes[i];
            if let Some(digit) = parse_single_digit_1_to_9(&cur.value) {
                let word_node = text_nodes[i + 1];
                if let Some(next_digit) = parse_single_digit_1_to_9(&word_node.value) {
                    if next_digit == digit + 1 {
                        i += 1;
                        continue;
                    }
                }
                if digit != expected_index {
                    i += 1;
                    continue;
                }

                let same_row = items.is_empty() || (cur.frame.min_y() - prev_index_y).abs() <= 12.0;
                if same_row {
                    if cur.frame.min_x() < window_frame.min_x() - 2.0
                        || cur.frame.min_x() >= right_limit - 4.0
                    {
                        break;
                    }
                    if word_node.frame.min_x() < cur.frame.min_x() - 2.0 {
                        break;
                    }
                    if !items.is_empty() && cur.frame.min_x() <= prev_text_x {
                        break;
                    }
                    if word_node.frame.min_x() >= right_limit {
                        break;
                    }
                } else if cur.frame.min_y() < prev_index_y {
                    break;
                }

                let combined_frame = cur.frame.union(word_node.frame);
                items.push(CandidateItem {
                    index: digit,
                    text: word_node.value.clone(),
                    frame: combined_frame,
                });
                expected_index += 1;
                prev_text_x = word_node.frame.min_x();
                prev_index_y = cur.frame.min_y();
                i += 2;
            } else {
                i += 1;
            }
        }

        if items.is_empty() {
            None
        } else {
            Some(CandidateSnapshot {
                timestamp,
                window_frame,
                items,
            })
        }
    }
}

fn parse_single_digit_1_to_9(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    if bytes.len() == 1 && (b'1'..=b'9').contains(&bytes[0]) {
        Some((bytes[0] - b'0') as usize)
    } else {
        None
    }
}
