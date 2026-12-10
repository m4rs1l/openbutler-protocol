//! Payload key rules shared by every dispatched action: the fixed
//! `requireString` / `requireInteger` helpers from `daemon-host.ts` L4210 and
//! L4216 (read 2026-11-16).
//!
//! One authority for the wording and the semantics — missing keys, wrong
//! types, empty strings, byte caps, and JS `Number.isInteger` range checks —
//! so both implementations answer identically. Envelope-level rules live in
//! `envelope`; these are the per-action payload rules.

use serde_json::Value;

use crate::error::ValidationError;

/// Maximum JSON values accepted before full deserialization.
pub const MAX_JSON_NODES: usize = 1_000_000;
/// Maximum nesting accepted before full deserialization.
pub const MAX_JSON_DEPTH: usize = 128;

/// Rejects structurally explosive JSON before `serde_json` builds its value tree.
pub fn check_json_budget(input: &[u8]) -> Result<(), ValidationError> {
    let mut nodes = 0usize;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut in_token = false;

    for byte in input {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => {
                nodes += 1;
                in_string = true;
                in_token = false;
            }
            b'{' | b'[' => {
                nodes += 1;
                depth += 1;
                in_token = false;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                in_token = false;
            }
            b',' | b':' | b' ' | b'\t' | b'\r' | b'\n' => in_token = false,
            _ => {
                if !in_token {
                    nodes += 1;
                }
                in_token = true;
            }
        }
        if nodes > MAX_JSON_NODES || depth > MAX_JSON_DEPTH {
            return Err(ValidationError::JsonBudget);
        }
    }
    Ok(())
}

/// `requireString(value, name, maxBytes)`: the value must be a non-empty
/// string of at most `max_bytes` UTF-8 bytes (`Buffer.byteLength(value,
/// 'utf8')` — a byte cap, deliberately not the UTF-16 length the envelope
/// uses for `id` and `action`).
pub fn require_string(
    value: Option<&Value>,
    name: &'static str,
    max_bytes: usize,
) -> Result<String, ValidationError> {
    match value {
        Some(Value::String(text)) if !text.is_empty() && text.len() <= max_bytes => {
            Ok(text.clone())
        }
        _ => Err(ValidationError::PayloadString { name, max_bytes }),
    }
}

/// `requireInteger(value, name, min, max)`: JS `Number.isInteger` followed by
/// an inclusive range — one message covers non-numbers, fractions, and
/// out-of-range values, exactly like the TypeScript template. The bounds fit
/// f64 exactly (the default cap is 2^53-1), so the comparison is honest.
pub fn require_integer(
    value: Option<&Value>,
    name: &'static str,
    min: u64,
    max: u64,
) -> Result<u64, ValidationError> {
    let number = value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite() && number.fract() == 0.0)
        .ok_or(ValidationError::PayloadInteger { name, min, max })?;
    if number < min as f64 || number > max as f64 {
        return Err(ValidationError::PayloadInteger { name, min, max });
    }
    Ok(number as u64)
}

/// `parseRetentionDuration` (retention.ts L9): `<digits><m|h|d|w>`, trimmed
/// and lowercased, a positive safe integer. One parser for every pruning
/// surface (`sessions.prune` and `ledger.prune` share it).
pub fn parse_duration(text: &str) -> Option<i64> {
    let normalized = text.trim().to_lowercase();
    // Split on the last character, never on the last byte: a multibyte unit
    // is a refusal, and `str::split_at` panics when the index is not a char
    // boundary (the payload is caller-controlled).
    let (unit_index, unit) = normalized.char_indices().next_back()?;
    let digits = &normalized[..unit_index];
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value: i128 = digits.parse().ok()?;
    if value <= 0 {
        return None;
    }
    let unit_ms: i128 = match unit {
        'm' => 60_000,
        'h' => 3_600_000,
        'd' => 86_400_000,
        'w' => 604_800_000,
        _ => return None,
    };
    let milliseconds = value * unit_ms;
    // The source requires a safe integer; everything else is a refusal.
    if milliseconds > 9_007_199_254_740_991 {
        return None;
    }
    i64::try_from(milliseconds).ok()
}
