//! Command Palette parser: math, unit conversions, timers, window snap,
//! workspace profiles, studio editor, web shortcuts, and custom TOML commands.

use crate::snap::SnapZone;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandAction {
    MathResult { expr: String, value: f64, formatted: String },
    UnitConvert { from: String, to: String, formatted: String },
    StartTimer { minutes: u32, label: String },
    SnapWindow(SnapZone),
    SwitchProfile(String),
    OpenStudio,
    RestoreTaskbar,
    WebSearch { engine: String, url: String },
    CustomCommand { trigger: String, target: String },
    SearchApps(String),
}

pub fn parse_command(input: &str, custom_commands: &BTreeMap<String, String>) -> CommandAction {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return CommandAction::SearchApps(String::new());
    }
    let lower = trimmed.to_ascii_lowercase();

    // Exact custom command prefix match
    if let Some((first, rest)) = split_first_word(trimmed) {
        if let Some(target) = custom_commands.get(&first.to_ascii_lowercase()) {
            let expanded = target.replace("{query}", rest);
            return CommandAction::CustomCommand {
                trigger: first.to_string(),
                target: expanded,
            };
        }
    }

    // Built-in shell actions
    if matches!(lower.as_str(), "studio" | "edit" | "customize" | "theme") {
        return CommandAction::OpenStudio;
    }
    if lower == "restore taskbar" || lower == "restore" {
        return CommandAction::RestoreTaskbar;
    }

    // Profile switch: "profile dev" / "p focus"
    if let Some(rest) = lower.strip_prefix("profile ").or_else(|| lower.strip_prefix("p ")) {
        let name = rest.trim();
        if !name.is_empty() {
            return CommandAction::SwitchProfile(name.to_string());
        }
    }

    // Window snap commands
    if let Some(zone) = match lower.as_str() {
        "snap left" | "left" | "left half" => Some(SnapZone::LeftHalf),
        "snap right" | "right" | "right half" => Some(SnapZone::RightHalf),
        "snap top" | "top half" => Some(SnapZone::TopHalf),
        "snap bottom" | "bottom half" => Some(SnapZone::BottomHalf),
        "snap center" | "center" | "focus" => Some(SnapZone::CenterFocus),
        "snap max" | "maximize" => Some(SnapZone::Maximize),
        "left third" => Some(SnapZone::LeftThird),
        "center third" => Some(SnapZone::CenterThird),
        "right third" => Some(SnapZone::RightThird),
        _ => None,
    } {
        return CommandAction::SnapWindow(zone);
    }

    // Timer: "timer 15" or "timer 25 deep work"
    if let Some(rest) = lower.strip_prefix("timer ") {
        let mut parts = rest.splitn(2, ' ');
        if let Some(mins) = parts.next().and_then(|s| s.parse::<u32>().ok()) {
            let label = parts.next().unwrap_or("Timer").trim().to_string();
            return CommandAction::StartTimer {
                minutes: mins.clamp(1, 600),
                label: if label.is_empty() { "Timer".to_string() } else { label },
            };
        }
    }

    // Web shortcuts: yt / gh / g / wiki / ddg / bing / npm / crates / maps / ai
    if let Some((prefix, q)) = split_first_word(trimmed) {
        if !q.is_empty() {
            let enc = url_encode(q);
            match prefix.to_ascii_lowercase().as_str() {
                "yt" => return CommandAction::WebSearch {
                    engine: "YouTube".into(),
                    url: format!("https://www.youtube.com/results?search_query={enc}"),
                },
                "gh" => return CommandAction::WebSearch {
                    engine: "GitHub".into(),
                    url: format!("https://github.com/search?q={enc}"),
                },
                "g" => return CommandAction::WebSearch {
                    engine: "Google".into(),
                    url: format!("https://www.google.com/search?q={enc}"),
                },
                "wiki" => return CommandAction::WebSearch {
                    engine: "Wikipedia".into(),
                    url: format!("https://en.wikipedia.org/wiki/Special:Search?search={enc}"),
                },
                "ddg" => return CommandAction::WebSearch {
                    engine: "DuckDuckGo".into(),
                    url: format!("https://duckduckgo.com/?q={enc}"),
                },
                "bing" => return CommandAction::WebSearch {
                    engine: "Bing".into(),
                    url: format!("https://www.bing.com/search?q={enc}"),
                },
                "npm" => return CommandAction::WebSearch {
                    engine: "npm".into(),
                    url: format!("https://www.npmjs.com/search?q={enc}"),
                },
                "crates" => return CommandAction::WebSearch {
                    engine: "crates.io".into(),
                    url: format!("https://crates.io/search?q={enc}"),
                },
                "maps" => return CommandAction::WebSearch {
                    engine: "Google Maps".into(),
                    url: format!("https://www.google.com/maps/search/{enc}"),
                },
                "ai" => return CommandAction::WebSearch {
                    engine: "Perplexity".into(),
                    url: format!("https://www.perplexity.ai/search?q={enc}"),
                },
                _ => {}
            }
        }
    }

    // Simple unit conversions: "100 km to mi", "72 f to c", "10 kg to lb"
    if let Some(conv) = try_unit_convert(&lower) {
        return conv;
    }

    // Simple arithmetic expression (+, -, *, /, parentheses)
    if let Some(val) = eval_simple_math(trimmed) {
        let formatted = if (val.fract()).abs() < 1e-9 {
            format!("{}", val.round() as i64)
        } else {
            format!("{:.4}", val).trim_end_matches('0').trim_end_matches('.').to_string()
        };
        return CommandAction::MathResult {
            expr: trimmed.to_string(),
            value: val,
            formatted,
        };
    }

    CommandAction::SearchApps(trimmed.to_string())
}

fn split_first_word(s: &str) -> Option<(&str, &str)> {
    let mut parts = s.splitn(2, char::is_whitespace);
    let first = parts.next()?;
    let rest = parts.next().unwrap_or("").trim();
    Some((first, rest))
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn try_unit_convert(s: &str) -> Option<CommandAction> {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.len() != 4 || (tokens[2] != "to" && tokens[2] != "in") {
        return None;
    }
    let v: f64 = tokens[0].parse().ok()?;
    let from = tokens[1];
    let to = tokens[3];
    let res = match (from, to) {
        ("km", "mi") => Some((v * 0.621371, "mi")),
        ("mi", "km") => Some((v / 0.621371, "km")),
        ("kg", "lb") | ("kg", "lbs") => Some((v * 2.20462, "lb")),
        ("lb", "kg") | ("lbs", "kg") => Some((v / 2.20462, "kg")),
        ("cm", "in") => Some((v / 2.54, "in")),
        ("in", "cm") => Some((v * 2.54, "cm")),
        ("c", "f") => Some((v * 9.0 / 5.0 + 32.0, "°F")),
        ("f", "c") => Some(((v - 32.0) * 5.0 / 9.0, "°C")),
        _ => None,
    }?;
    Some(CommandAction::UnitConvert {
        from: format!("{v} {from}"),
        to: to.to_string(),
        formatted: format!("{:.2} {}", res.0, res.1),
    })
}

/// Safe recursive-descent arithmetic evaluator (requires at least one operator).
fn eval_simple_math(s: &str) -> Option<f64> {
    if !s.chars().any(|c| matches!(c, '+' | '-' | '*' | '/')) {
        return None;
    }
    if !s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | '*' | '/' | '(' | ')' | ' ')) {
        return None;
    }
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut pos = 0usize;
    let v = parse_expr(&bytes, &mut pos)?;
    if pos == bytes.len() && v.is_finite() { Some(v) } else { None }
}

fn parse_expr(b: &[u8], i: &mut usize) -> Option<f64> {
    let mut lhs = parse_term(b, i)?;
    while *i < b.len() {
        match b[*i] {
            b'+' => { *i += 1; lhs += parse_term(b, i)?; }
            b'-' => { *i += 1; lhs -= parse_term(b, i)?; }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_term(b: &[u8], i: &mut usize) -> Option<f64> {
    let mut lhs = parse_factor(b, i)?;
    while *i < b.len() {
        match b[*i] {
            b'*' => { *i += 1; lhs *= parse_factor(b, i)?; }
            b'/' => {
                *i += 1;
                let rhs = parse_factor(b, i)?;
                if rhs.abs() < 1e-12 { return None; }
                lhs /= rhs;
            }
            _ => break,
        }
    }
    Some(lhs)
}

fn parse_factor(b: &[u8], i: &mut usize) -> Option<f64> {
    if *i >= b.len() { return None; }
    if b[*i] == b'-' {
        *i += 1;
        return Some(-parse_factor(b, i)?);
    }
    if b[*i] == b'(' {
        *i += 1;
        let v = parse_expr(b, i)?;
        if *i < b.len() && b[*i] == b')' {
            *i += 1;
            return Some(v);
        }
        return None;
    }
    let start = *i;
    while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.') {
        *i += 1;
    }
    if *i == start { return None; }
    std::str::from_utf8(&b[start..*i]).ok()?.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_math_units_timer_and_snap() {
        let custom = BTreeMap::new();
        assert_eq!(
            parse_command("(12 + 8) * 3", &custom),
            CommandAction::MathResult { expr: "(12 + 8) * 3".into(), value: 60.0, formatted: "60".into() }
        );
        assert_eq!(
            parse_command("timer 25 deep work", &custom),
            CommandAction::StartTimer { minutes: 25, label: "deep work".into() }
        );
        assert_eq!(parse_command("snap left", &custom), CommandAction::SnapWindow(SnapZone::LeftHalf));
        match parse_command("100 c to f", &custom) {
            CommandAction::UnitConvert { formatted, .. } => assert_eq!(formatted, "212.00 °F"),
            other => panic!("unexpected: {other:?}"),
        }
        match parse_command("wiki rust", &custom) {
            CommandAction::WebSearch { engine, url } => {
                assert_eq!(engine, "Wikipedia");
                assert!(url.contains("wikipedia.org"));
            }
            other => panic!("unexpected: {other:?}"),
        }
        match parse_command("crates windows", &custom) {
            CommandAction::WebSearch { engine, url } => {
                assert_eq!(engine, "crates.io");
                assert!(url.contains("crates.io"));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }
}
