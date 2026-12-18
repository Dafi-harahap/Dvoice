mod audio_dsp;
mod studio_ops;

use audio_dsp::{AudioBuffer, DspOptions};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use reqwest::{multipart, Client};
use serde::{Deserialize, Serialize};
use studio_ops::{parse_srt, split_audiobook_chunks, SrtCue};

#[derive(Serialize)]
struct AudioOutput {
    wav_base64: String,
    duration_ms: u64,
    sample_rate: u32,
}

#[derive(Deserialize)]
struct DubAssemblyItem {
    start_ms: u64,
    end_ms: u64,
    wav_base64: String,
}

#[tauri::command]
async fn omnivoice_health(server_url: String, api_key: Option<String>) -> Result<String, String> {
    let url = format!("{}/health", server_url.trim_end_matches('/'));
    let mut req = Client::new().get(&url);
    if let Some(k) = api_key.filter(|s| !s.trim().is_empty()) {
        req = req.bearer_auth(k.trim());
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("HTTP {status}: {body}"));
    }
    Ok(body)
}

#[tauri::command]
async fn omnivoice_tts_json(
    server_url: String,
    api_key: Option<String>,
    payload_json: String,
) -> Result<String, String> {
    let url = format!("{}/v1/audio/speech", server_url.trim_end_matches('/'));
    let mut req = Client::new()
        .post(&url)
        .header("Content-Type", "application/json")
        .body(payload_json);
    if let Some(k) = api_key.filter(|s| !s.trim().is_empty()) {
        req = req.bearer_auth(k.trim());
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        let err = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {err}"));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
async fn omnivoice_tts_clone(
    server_url: String,
    api_key: Option<String>,
    text: String,
    language: String,
    speed: f32,
    num_step: u32,
    ref_wav_base64: String,
    ref_text: Option<String>,
) -> Result<String, String> {
    let raw_ref = B64.decode(&ref_wav_base64).map_err(|e| e.to_string())?;
    let mut ref_buf = AudioBuffer::from_wav_bytes(&raw_ref)?;
    ref_buf.process(&DspOptions {
        trim_start_ms: None,
        trim_end_ms: Some(15_000),
        trim_silence: Some(true),
        highpass_hz: Some(80.0),
        noise_gate: Some(0.01),
        compressor_threshold: Some(0.6),
        compressor_ratio: Some(2.0),
        speed_factor: None,
        normalize_peak: Some(0.92),
    });
    let cleaned_ref = ref_buf.to_wav_bytes()?;

    let mut form = multipart::Form::new()
        .text("model", "omnivoice")
        .text("input", text)
        .text("language", language)
        .text("speed", speed.to_string())
        .text("num_step", num_step.to_string())
        .text("response_format", "wav")
        .part(
            "ref_audio",
            multipart::Part::bytes(cleaned_ref)
                .file_name("reference.wav")
                .mime_str("audio/wav")
                .map_err(|e| e.to_string())?,
        );
    if let Some(rt) = ref_text.filter(|s| !s.trim().is_empty()) {
        form = form.text("ref_text", rt);
    }

    let url = format!("{}/v1/audio/speech", server_url.trim_end_matches('/'));
    let mut req = Client::new().post(&url).multipart(form);
    if let Some(k) = api_key.filter(|s| !s.trim().is_empty()) {
        req = req.bearer_auth(k.trim());
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        let err = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {err}"));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    Ok(B64.encode(bytes))
}

#[tauri::command]
async fn omnivoice_transcribe(
    server_url: String,
    api_key: Option<String>,
    wav_base64: String,
    language: Option<String>,
) -> Result<String, String> {
    let raw = B64.decode(&wav_base64).map_err(|e| e.to_string())?;
    let mut form = multipart::Form::new()
        .text("model", "whisper-1")
        .part(
            "file",
            multipart::Part::bytes(raw)
                .file_name("audio.wav")
                .mime_str("audio/wav")
                .map_err(|e| e.to_string())?,
        );
    if let Some(lang) = language.filter(|s| !s.trim().is_empty() && s.trim() != "auto") {
        form = form.text("language", lang.trim().to_string());
    }
    let url = format!("{}/v1/audio/transcriptions", server_url.trim_end_matches('/'));
    let mut req = Client::new().post(&url).multipart(form);
    if let Some(k) = api_key.filter(|s| !s.trim().is_empty()) {
        req = req.bearer_auth(k.trim());
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("HTTP {status}: {body}"));
    }
    Ok(body)
}

#[tauri::command]
fn dsp_process_wav(wav_base64: String, options: DspOptions) -> Result<AudioOutput, String> {
    let raw = B64.decode(&wav_base64).map_err(|e| e.to_string())?;
    let mut buf = AudioBuffer::from_wav_bytes(&raw)?;
    buf.process(&options);
    let out = buf.to_wav_bytes()?;
    Ok(AudioOutput {
        wav_base64: B64.encode(out),
        duration_ms: buf.duration_ms(),
        sample_rate: buf.sample_rate,
    })
}

#[tauri::command]
fn split_audiobook(text: String, max_chars: usize) -> Vec<String> {
    split_audiobook_chunks(&text, max_chars)
}

#[tauri::command]
fn concat_wavs(wavs_base64: Vec<String>, pause_ms: u64) -> Result<AudioOutput, String> {
    let mut bufs = Vec::with_capacity(wavs_base64.len());
    let mut sr = 24_000_u32;
    for b64 in wavs_base64 {
        let raw = B64.decode(&b64).map_err(|e| e.to_string())?;
        let buf = AudioBuffer::from_wav_bytes(&raw)?;
        sr = buf.sample_rate;
        bufs.push(buf);
    }
    let mut merged = AudioBuffer::concat(&bufs, pause_ms, sr);
    merged.normalize(0.92);
    let out = merged.to_wav_bytes()?;
    Ok(AudioOutput {
        wav_base64: B64.encode(out),
        duration_ms: merged.duration_ms(),
        sample_rate: merged.sample_rate,
    })
}

#[tauri::command]
fn parse_dub_srt(srt: String) -> Result<Vec<SrtCue>, String> {
    parse_srt(&srt)
}

#[tauri::command]
fn assemble_dub_timeline(items: Vec<DubAssemblyItem>) -> Result<AudioOutput, String> {
    let total_end = items.iter().map(|i| i.end_ms).max().unwrap_or(1000);
    let mut timeline = AudioBuffer::silence(24_000, total_end + 500);
    for item in items {
        let raw = B64.decode(&item.wav_base64).map_err(|e| e.to_string())?;
        let mut buf = AudioBuffer::from_wav_bytes(&raw)?;
        let slot_ms = item.end_ms.saturating_sub(item.start_ms).max(200);
        let actual_ms = buf.duration_ms();
        if actual_ms > slot_ms {
            let ratio = (actual_ms as f32 / slot_ms as f32).clamp(1.0, 1.8);
            buf.time_stretch(ratio);
        }
        timeline.mix_at(&buf, item.start_ms);
    }
    timeline.normalize(0.92);
    let out = timeline.to_wav_bytes()?;
    Ok(AudioOutput {
        wav_base64: B64.encode(out),
        duration_ms: timeline.duration_ms(),
        sample_rate: timeline.sample_rate,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            omnivoice_health,
            omnivoice_tts_json,
            omnivoice_tts_clone,
            omnivoice_transcribe,
            dsp_process_wav,
            split_audiobook,
            concat_wavs,
            parse_dub_srt,
            assemble_dub_timeline,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DVoice");
}
