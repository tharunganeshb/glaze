//! Smart clipboard paste transformations (beyond Smooth's plain clipboard list).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartPasteMode {
    PlainTrimmed,
    SingleLine,
    StripUrlTrackers,
    PrettyJson,
}

const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "fbclid",
    "gclid",
    "dclid",
    "msclkid",
    "mc_cid",
    "mc_eid",
    "si",
    "igsh",
];

pub fn smart_paste(input: &str, mode: SmartPasteMode) -> String {
    match mode {
        SmartPasteMode::PlainTrimmed => input.trim().to_string(),
        SmartPasteMode::SingleLine => input
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        SmartPasteMode::StripUrlTrackers => strip_tracking_params(input.trim()),
        SmartPasteMode::PrettyJson => match serde_json::from_str::<serde_json::Value>(input.trim()) {
            Ok(val) => serde_json::to_string_pretty(&val).unwrap_or_else(|_| input.to_string()),
            Err(_) => input.to_string(),
        },
    }
}

fn strip_tracking_params(url: &str) -> String {
    let Some((base, rest)) = url.split_once('?') else {
        return url.to_string();
    };
    let (query, fragment) = match rest.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (rest, None),
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            !key.is_empty() && !TRACKING_PARAMS.contains(&key.as_str())
        })
        .collect();

    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utm_and_preserves_real_params_and_fragment() {
        let u = "https://example.com/item?id=42&utm_source=x&fbclid=abc#specs";
        assert_eq!(
            smart_paste(u, SmartPasteMode::StripUrlTrackers),
            "https://example.com/item?id=42#specs"
        );
    }

    #[test]
    fn pretty_prints_json() {
        let j = r#"{"a":1,"b":[2,3]}"#;
        let out = smart_paste(j, SmartPasteMode::PrettyJson);
        assert!(out.contains('\n'));
        assert!(out.contains("\"a\": 1"));
    }
}
