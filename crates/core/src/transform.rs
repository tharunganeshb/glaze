//! Smart clipboard paste transformations (URL tracker stripping, Pretty JSON, Single-Line).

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
];

pub fn smart_paste(input: &str, mode: SmartPasteMode) -> String {
    match mode {
        SmartPasteMode::PlainTrimmed => input.trim().to_string(),
        SmartPasteMode::SingleLine => input.split_whitespace().collect::<Vec<_>>().join(" "),
        SmartPasteMode::StripUrlTrackers => strip_tracking_params(input.trim()),
        SmartPasteMode::PrettyJson => match serde_json::from_str::<serde_json::Value>(input.trim())
        {
            Ok(val) => serde_json::to_string_pretty(&val).unwrap_or_else(|_| input.to_string()),
            Err(_) => input.to_string(),
        },
    }
}

fn strip_tracking_params(url: &str) -> String {
    let lower_head = url.get(..8).unwrap_or("").to_ascii_lowercase();
    if !(lower_head.starts_with("http://") || lower_head.starts_with("https://")) {
        return url.to_string();
    }
    // Split fragment '#' FIRST so SPA hash routes with '?' aren't mangled
    let (before_frag, fragment) = match url.split_once('#') {
        Some((pre, f)) => (pre, Some(f)),
        None => (url, None),
    };
    let Some((base, query)) = before_frag.split_once('?') else {
        return url.to_string();
    };
    let host_lower = base
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_yt = host_lower.contains("youtube.com") || host_lower.contains("youtu.be");
    let is_ig = host_lower.contains("instagram.com");

    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            if key.is_empty() || TRACKING_PARAMS.contains(&key.as_str()) {
                return false;
            }
            if key == "si" && is_yt {
                return false;
            }
            if key == "igsh" && is_ig {
                return false;
            }
            true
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
        // Preserves hash fragment containing '?' and non-URL text
        let spa = "https://example.com/#/route?utm_source=x";
        assert_eq!(smart_paste(spa, SmartPasteMode::StripUrlTrackers), spa);
        assert_eq!(
            smart_paste("Ready? & go", SmartPasteMode::StripUrlTrackers),
            "Ready? & go"
        );
        // Scopes 'si' to YouTube only
        assert_eq!(
            smart_paste("https://youtu.be/abc?si=123&t=40", SmartPasteMode::StripUrlTrackers),
            "https://youtu.be/abc?t=40"
        );
        assert_eq!(
            smart_paste("https://docs.example.com/page?si=keep", SmartPasteMode::StripUrlTrackers),
            "https://docs.example.com/page?si=keep"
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
