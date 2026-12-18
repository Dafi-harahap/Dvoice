use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SrtCue {
    pub index: usize,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub recommended_speed: f32,
}

pub fn split_audiobook_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let limit = max_chars.max(80);
    let mut chunks = Vec::new();
    let mut cur = String::new();
    for sentence in text.split_inclusive(['.', '!', '?', '\n']) {
        let s = sentence.trim();
        if s.is_empty() {
            continue;
        }
        if !cur.is_empty() && cur.len() + s.len() + 1 > limit {
            chunks.push(cur.clone());
            cur.clear();
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(s);
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks
}

fn parse_ts(ts: &str) -> Result<u64, String> {
    let clean = ts.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    if parts.len() != 3 {
        return Err(format!("timestamp SRT tidak valid: {ts}"));
    }
    let h: u64 = parts[0].parse().map_err(|_| format!("jam invalid: {ts}"))?;
    let m: u64 = parts[1].parse().map_err(|_| format!("menit invalid: {ts}"))?;
    let sp: Vec<&str> = parts[2].split('.').collect();
    let s: u64 = sp[0].parse().map_err(|_| format!("detik invalid: {ts}"))?;
    let ms: u64 = if sp.len() > 1 {
        sp[1].chars().take(3).collect::<String>().parse().unwrap_or(0)
    } else {
        0
    };
    Ok((((h * 60 + m) * 60) + s) * 1000 + ms)
}

pub fn parse_srt(srt: &str) -> Result<Vec<SrtCue>, String> {
    let mut cues = Vec::new();
    for block in srt.replace("\r\n", "\n").split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() < 3 {
            continue;
        }
        let mut arrow = lines[1].split("-->");
        let start_ms = parse_ts(arrow.next().ok_or("missing start")?)?;
        let end_ms = parse_ts(arrow.next().ok_or("missing end")?)?;
        let text = lines[2..].join(" ");
        let slot_sec = ((end_ms.saturating_sub(start_ms)) as f32 / 1000.0).max(0.25);
        let words = text.split_whitespace().count().max(1) as f32;
        let recommended_speed = ((words / 2.6) / slot_sec).clamp(0.8, 1.65);
        cues.push(SrtCue {
            index: cues.len() + 1,
            start_ms,
            end_ms,
            text,
            recommended_speed,
        });
    }
    if cues.is_empty() {
        return Err("tidak ada blok SRT yang valid".into());
    }
    Ok(cues)
}
