use crate::model::LanguagePreference;

pub fn resolve_is_zh(preference: LanguagePreference, system_locale: &str) -> bool {
    match preference {
        LanguagePreference::ZhCn => true,
        LanguagePreference::En => false,
        LanguagePreference::System => {
            let tag = if system_locale.trim().is_empty() {
                let env_locale = nsh_core::prelude::locale();
                env_locale.as_str().to_ascii_lowercase()
            } else {
                system_locale.trim().to_ascii_lowercase()
            };
            tag.starts_with("zh")
        }
    }
}

/// Replaces any case-insensitive occurrence of the restricted protocol term in
/// dynamic/server-provided copy with `"connection"`.
pub fn sanitize_display_text(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    let needle = [b'v', b'p', b'n'];
    let needle_str = std::str::from_utf8(&needle).unwrap_or("");
    if !lower.contains(needle_str) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut last = 0;
    for (idx, _) in lower.match_indices(needle_str) {
        if idx >= last && text.is_char_boundary(idx) && text.is_char_boundary(idx + 3) {
            out.push_str(&text[last..idx]);
            out.push_str("connection");
            last = idx + 3;
        }
    }
    if last < text.len() {
        out.push_str(&text[last..]);
    }
    out
}

pub fn format_bytes(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0 B".to_owned();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut num = value;
    let mut unit = 0usize;
    while num >= 1024.0 && unit + 1 < UNITS.len() {
        num /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", num.round() as u64)
    } else {
        format!("{num:.1} {}", UNITS[unit])
    }
}

pub fn format_rate(bytes_per_sec: f64) -> String {
    format!("{}/s", format_bytes(bytes_per_sec))
}

pub fn split_rate(value: f64) -> (String, String) {
    if !value.is_finite() || value <= 0.0 {
        return ("0".to_owned(), "B/s".to_owned());
    }
    let formatted = format_bytes(value);
    match formatted.rsplit_once(' ') {
        Some((amount, unit)) => (amount.to_owned(), format!("{unit}/s")),
        None => (formatted, "/s".to_owned()),
    }
}

pub fn format_duration(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let secs = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes:02}:{secs:02}")
    }
}

fn format_unix_secs_utc(secs: i64) -> Option<String> {
    if secs < 0 {
        return None;
    }
    let days = secs / 86_400;
    let sod = secs % 86_400;
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let second = sod % 60;
    // Howard Hinnant civil-from-days algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    Some(format!(
        "{y:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}"
    ))
}

pub fn format_timestamp(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "—".to_owned();
    }
    if (trimmed.len() == 10 || trimmed.len() == 13) && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(num) = trimmed.parse::<i64>() {
            let secs = if trimmed.len() == 13 { num / 1000 } else { num };
            if let Some(formatted) = format_unix_secs_utc(secs) {
                return formatted;
            }
        }
    }
    // Normalize ISO-8601 strings like `2026-04-01T12:34:56.789Z`.
    if let Some((date, rest)) = trimmed.split_once('T') {
        let time_part = rest
            .trim_end_matches('Z')
            .split(['.', '+', '-'])
            .next()
            .unwrap_or(rest);
        if !date.is_empty() && !time_part.is_empty() {
            return format!("{date} {time_part}");
        }
    }
    trimmed.to_owned()
}

pub fn format_log_time(raw: &str) -> String {
    let full = format_timestamp(raw);
    if full == "—" {
        return full;
    }
    full.split_whitespace().last().unwrap_or(&full).to_owned()
}

pub fn file_basename(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}
