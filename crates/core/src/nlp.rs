//! Natural-language calendar event parser & accent-insensitive search utilities (Glaze v6.0).
//!
//! Supports quick entries like `"Dentist tomorrow 3pm"`, `"Standup at 10:30"`,
//! `"Review today 18:00"`, `"Call Alex 4:15 pm"` while explicitly ignoring currency prices
//! (`$3.50`, `€12.99`, `₹500`) so prices are never misread as clock times.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedEvent {
    pub title: String,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub time_label: String,
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

pub fn add_days(mut year: i32, mut month: u32, mut day: i32, delta: i32) -> (i32, u32, u32) {
    day += delta;
    while day < 1 {
        if month == 1 {
            month = 12;
            year -= 1;
        } else {
            month -= 1;
        }
        day += days_in_month(year, month) as i32;
    }
    loop {
        let dim = days_in_month(year, month) as i32;
        if day <= dim {
            break;
        }
        day -= dim;
        if month == 12 {
            month = 1;
            year += 1;
        } else {
            month += 1;
        }
    }
    (year, month, day as u32)
}

/// Accent-insensitive lowercase fold for fast Start Menu & Palette matching (`cafe` matches `Café`).
pub fn fold_ascii_lower(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let folded = match ch {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'Ç' | 'ç' | 'Ć' | 'ć' | 'Č' | 'č' => 'c',
            'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' | 'Ę' | 'ę' => 'e',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
            'Ñ' | 'ñ' | 'Ń' | 'ń' => 'n',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'Ś' | 'ś' | 'Š' | 'š' => 's',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
            'Ý' | 'ý' | 'ÿ' => 'y',
            'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => 'z',
            'Ł' | 'ł' => 'l',
            other => other.to_ascii_lowercase(),
        };
        out.push(folded);
    }
    out
}

fn is_price_token(tok: &str) -> bool {
    tok.starts_with('$')
        || tok.starts_with('€')
        || tok.starts_with('£')
        || tok.starts_with('₹')
        || tok.starts_with('¥')
        || tok.to_ascii_lowercase().starts_with("rs")
        || tok.to_ascii_lowercase().starts_with("usd")
        || tok.to_ascii_lowercase().starts_with("inr")
}

/// Parses `"3pm"`, `"3:30pm"`, `"14:15"`, or paired `("3", "pm")`. Never parses prices (`$3.50`).
fn parse_time_token(tok: &str, next: Option<&str>) -> Option<(u32, u32, bool)> {
    if is_price_token(tok) {
        return None;
    }
    let clean = tok.trim_matches(|c: char| matches!(c, ',' | ';' | '.'));
    if clean.is_empty() || clean.contains('.') {
        return None;
    }
    let lower = clean.to_ascii_lowercase();
    let (body, suffix_opt, used_next) = if let Some(b) = lower.strip_suffix("am") {
        (b, Some("am"), false)
    } else if let Some(b) = lower.strip_suffix("pm") {
        (b, Some("pm"), false)
    } else if let Some(n) = next {
        let nl = n.trim_matches(|c: char| matches!(c, ',' | ';' | '.')).to_ascii_lowercase();
        if nl == "am" || nl == "pm" {
            (lower.as_str(), Some(if nl == "am" { "am" } else { "pm" }), true)
        } else {
            (lower.as_str(), None, false)
        }
    } else {
        (lower.as_str(), None, false)
    };

    let (mut h, m) = if let Some((hs, ms)) = body.split_once(':') {
        let hh = hs.parse::<u32>().ok()?;
        let mm = ms.parse::<u32>().ok()?;
        if mm >= 60 {
            return None;
        }
        (hh, mm)
    } else if suffix_opt.is_some() {
        let hh = body.parse::<u32>().ok()?;
        (hh, 0)
    } else {
        return None;
    };

    match suffix_opt {
        Some("am") => {
            if h == 0 || h > 12 {
                return None;
            }
            if h == 12 {
                h = 0;
            }
        }
        Some("pm") => {
            if h == 0 || h > 12 {
                return None;
            }
            if h != 12 {
                h += 12;
            }
        }
        _ => {
            if h >= 24 {
                return None;
            }
        }
    }
    Some((h, m, used_next))
}

/// Parses a natural-language event such as `"Dentist tomorrow 3pm"` or `"Standup 10:30"`.
/// Requires at least a valid time token AND a non-empty event title.
pub fn parse_natural_event(
    input: &str,
    today_y: i32,
    today_m: u32,
    today_d: u32,
) -> Option<ParsedEvent> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }

    let mut day_offset = 0i32;
    let mut found_time: Option<(u32, u32)> = None;
    let mut title_parts: Vec<&str> = Vec::new();
    let mut i = 0usize;

    while i < tokens.len() {
        let t = tokens[i];
        let tl = t.trim_matches(|c: char| matches!(c, ',' | ';')).to_ascii_lowercase();
        if tl == "today" {
            day_offset = 0;
            i += 1;
            continue;
        }
        if tl == "tomorrow" || tl == "tmrw" || tl == "tmr" {
            day_offset = 1;
            i += 1;
            continue;
        }
        if tl == "at" && i + 1 < tokens.len() {
            if parse_time_token(tokens[i + 1], tokens.get(i + 2).copied()).is_some() {
                i += 1;
                continue;
            }
        }
        if found_time.is_none() {
            if let Some((h, m, used_next)) = parse_time_token(t, tokens.get(i + 1).copied()) {
                found_time = Some((h, m));
                i += if used_next { 2 } else { 1 };
                continue;
            }
        }
        title_parts.push(t);
        i += 1;
    }

    let (hour, minute) = found_time?;
    let title = title_parts.join(" ").trim().to_string();
    if title.is_empty() {
        return None;
    }
    let (year, month, day) = add_days(today_y, today_m, today_d as i32, day_offset);
    let time_label = format!("{hour:02}:{minute:02}");
    Some(ParsedEvent {
        title,
        year,
        month,
        day,
        hour,
        minute,
        time_label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_natural_events_and_ignores_prices() {
        let ev = parse_natural_event("Dentist tomorrow 3pm", 2026, 12, 27).unwrap();
        assert_eq!(ev.title, "Dentist");
        assert_eq!((ev.year, ev.month, ev.day), (2026, 12, 28));
        assert_eq!((ev.hour, ev.minute), (15, 0));

        let ev2 = parse_natural_event("Standup at 10:30 am", 2026, 12, 31).unwrap();
        assert_eq!(ev2.title, "Standup");
        assert_eq!((ev2.hour, ev2.minute), (10, 30));

        // Prices must NEVER be parsed as times
        assert!(parse_natural_event("Coffee $3.50", 2026, 12, 27).is_none());
    }

    #[test]
    fn folds_accents_for_search() {
        assert_eq!(fold_ascii_lower("Café Résumé"), "cafe resume");
        assert_eq!(fold_ascii_lower("Über Łódź"), "uber lodz");
    }
}
