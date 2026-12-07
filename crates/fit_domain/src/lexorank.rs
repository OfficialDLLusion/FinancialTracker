// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

use serde::{Deserialize, Serialize};

const BASE: u8 = 36;
const DEFAULT_LEN: usize = 6;
const MID_DIGIT: u8 = 18; // 'i'

/// Fractional base 36 (`0..9a..z`) rank string supporting O(1) drag and drop insertion.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type)]
pub struct LexoRank(pub String);

impl LexoRank {
    /// Returns the midpoint rank `"hzzzzz"`.
    pub fn initial() -> Self {
        Self("hzzzzz".to_string())
    }

    /// Accepts only lower case base 36 ranks of sane length (values arriving from the UI).
    pub fn parse(raw: String) -> Option<Self> {
        let valid = (1..=512).contains(&raw.len())
            && raw.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        valid.then_some(Self(raw))
    }

    /// Computes a rank strictly ordered between `prev` and `next` in ASCII order.
    pub fn between(prev: Option<&LexoRank>, next: Option<&LexoRank>) -> Self {
        match (prev, next) {
            (None, None) => Self::initial(),
            (None, Some(n)) => between_strings("", n.0.as_str()),
            (Some(p), None) => between_strings(p.0.as_str(), ""),
            (Some(p), Some(n)) => {
                if p.0 >= n.0 {
                    // Fallback strictly greater than `p` when callers pass unordered bounds.
                    between_strings(p.0.as_str(), "")
                } else {
                    between_strings(p.0.as_str(), n.0.as_str())
                }
            }
        }
    }

    /// Generates `count` evenly spaced, strictly increasing base 36 ranks.
    pub fn rebalance(count: usize) -> Vec<Self> {
        if count == 0 {
            return Vec::new();
        }
        if count == 1 {
            return vec![Self::initial()];
        }

        // 36^6 = 2,176,782,336 slots; use 8 chars if needed for very large lists.
        let width = if count >= 1_000_000 { 8 } else { DEFAULT_LEN };
        let space = 36u128.pow(width as u32);
        let step = space / ((count as u128) + 1);

        let mut ranks = Vec::with_capacity(count);
        let mut prev_val = 0u128;

        for idx in 1..=count {
            let mut val = step.saturating_mul(idx as u128);
            if val <= prev_val {
                val = prev_val + 1;
            }
            if val >= space {
                val = space - 1;
            }
            prev_val = val;
            let mut encoded = encode_fixed_base36(val, width);
            if encoded.ends_with('0') {
                encoded.push('i');
            }
            ranks.push(Self(encoded));
        }

        ranks
    }
}

fn between_strings(prev: &str, next: &str) -> LexoRank {
    let p_bytes = prev.as_bytes();
    let n_bytes = next.as_bytes();
    let has_next = !n_bytes.is_empty();

    let mut out = String::with_capacity(p_bytes.len().max(n_bytes.len()) + 2);
    let mut i = 0usize;

    loop {
        let p_digit = p_bytes.get(i).copied().map(char_to_digit).unwrap_or(0);
        let n_digit = if has_next {
            n_bytes.get(i).copied().map(char_to_digit).unwrap_or(BASE)
        } else {
            BASE
        };

        if p_digit + 1 < n_digit {
            let mid = (p_digit + n_digit) / 2;
            out.push(digit_to_char(mid));
            break;
        }

        if p_digit < n_digit {
            // Adjacent digits (`p_digit + 1 == n_digit`): lock prefix on `p` side.
            // Any subsequent digits from `p[i+1..]` only need to beat `p` while staying `< BASE`.
            out.push(digit_to_char(p_digit));
            let mut j = i + 1;
            loop {
                let p_tail = p_bytes.get(j).copied().map(char_to_digit).unwrap_or(0);
                if p_tail + 1 < BASE {
                    let mid = (p_tail + BASE) / 2;
                    out.push(digit_to_char(mid));
                    return LexoRank(out);
                }
                out.push(digit_to_char(p_tail));
                j += 1;
            }
        }

        // Equal digits: copy and advance.
        out.push(digit_to_char(p_digit));
        i += 1;

        if i > p_bytes.len() + n_bytes.len() + 16 {
            out.push(digit_to_char(MID_DIGIT));
            break;
        }
    }

    if out.ends_with('0') {
        out.push(digit_to_char(MID_DIGIT));
    }

    LexoRank(out)
}

fn char_to_digit(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'z' => byte - b'a' + 10,
        b'A'..=b'Z' => byte - b'A' + 10,
        _ => 0,
    }
}

fn digit_to_char(digit: u8) -> char {
    let clamped = digit.min(BASE - 1);
    match clamped {
        0..=9 => (b'0' + clamped) as char,
        10..=35 => (b'a' + (clamped - 10)) as char,
        _ => 'z',
    }
}

fn encode_fixed_base36(mut val: u128, width: usize) -> String {
    let mut buf = vec!['0'; width];
    for pos in (0..width).rev() {
        let rem = (val % 36) as u8;
        buf[pos] = digit_to_char(rem);
        val /= 36;
    }
    buf.into_iter().collect()
}
