//! Provider clients: model catalogs, streaming chat, image generation.
//!
//! Together, OpenAI, Gemini (via Google's OpenAI-compatible endpoint) and xAI
//! share the Chat Completions wire format; Anthropic uses its Messages API.

use crate::data::{self, Effort, ModelInfo, ModelKind, Provider};
use base64::Engine;
use futures::channel::mpsc;
use futures::{SinkExt, Stream, StreamExt};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(concat!("Consortium/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("HTTP client")
});

const ANTHROPIC_VERSION: &str = "2026-10-21";

fn base_url(provider: Provider) -> String {
    match provider {
        Provider::Together => {
            std::env::var("CONSORTIUM_API_BASE").unwrap_or_else(|_| "https://api.together.xyz/v1".into())
        }
        Provider::OpenAI => "https://api.openai.com/v1".into(),
        Provider::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai".into(),
        Provider::Xai => "https://api.x.ai/v1".into(),
        Provider::Anthropic => "https://api.anthropic.com/v1".into(),
    }
}

fn authed(provider: Provider, req: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    match provider {
        Provider::Anthropic => req.header("x-api-key", key.trim()).header("anthropic-version", ANTHROPIC_VERSION),
        _ => req.bearer_auth(key.trim()),
    }
}

fn error_message(provider: Provider, status: reqwest::StatusCode, body: &str) -> String {
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return format!("{} rejected the API key. Check it in Settings.", provider.label());
    }
    let v = serde_json::from_str::<Value>(body).ok();
    let detail = v.as_ref().and_then(|v| {
        let v = if v.is_array() { &v[0] } else { v };
        v.pointer("/error/message")
            .or_else(|| v.get("message"))
            .or_else(|| v.get("error"))
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    match detail {
        Some(d) => d,
        None if body.trim().is_empty() => format!("{} returned HTTP {status}", provider.label()),
        None => format!("{} returned HTTP {status}: {}", provider.label(), body.chars().take(300).collect::<String>()),
    }
}

/// True when an error means "this model can't be used with this key".
pub fn is_access_error(message: &str) -> bool {
    let m = message.to_lowercase();
    [
        "non-serverless",
        "dedicated endpoint",
        "does not exist",
        "do not have access",
        "not have access",
        "model_not_found",
        "model not found",
        "only supported in v1/responses",
        "not a chat model",
    ]
    .iter()
    .any(|n| m.contains(n))
}

// ---------- Model catalogs ----------

async fn get_json(provider: Provider, key: &str, url: String) -> Result<Value, String> {
    let resp = authed(provider, CLIENT.get(url), key)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Couldn't reach {}: {e}", provider.label()))?;
    let status = resp.status();
    let body = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(error_message(provider, status, &body));
    }
    serde_json::from_str(&body).map_err(|e| format!("Unexpected response from {}: {e}", provider.label()))
}

fn model(provider: Provider, id: &str, display: Option<&str>, kind: ModelKind) -> ModelInfo {
    let (family, variant) = data::simple_name(provider, id, display);
    ModelInfo {
        provider,
        id: id.to_string(),
        family,
        variant,
        kind,
        vision: kind == ModelKind::Chat && data::is_vision_model(provider, id),
        context_length: None,
        price_in: None,
        price_out: None,
        max_output: None,
        created: 0,
    }
}

fn has_date_snapshot(id: &str) -> bool {
    let b = id.as_bytes();
    (0..b.len().saturating_sub(9)).any(|i| {
        b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 5..i + 7].iter().all(u8::is_ascii_digit)
            && b[i + 7] == b'-'
            && b[i + 8..i + 10].iter().all(u8::is_ascii_digit)
    })
}

/// Lists the chat and image models this key can use.
pub async fn list_models(provider: Provider, key: String) -> Result<Vec<ModelInfo>, String> {
    let base = base_url(provider);
    let mut models = match provider {
        Provider::Together => {
            let v = get_json(provider, &key, format!("{base}/models")).await?;
            let list = v.as_array().or_else(|| v.get("data").and_then(Value::as_array)).ok_or("Unexpected model list")?;
            list.iter()
                .filter_map(|m| {
                    let id = m.get("id")?.as_str()?;
                    // Spot and priority-tier copies of the same model.
                    if id.ends_with("-spot") || id.ends_with("-fast") {
                        return None;
                    }
                    let kind = match m.get("type").and_then(Value::as_str)? {
                        "chat" => ModelKind::Chat,
                        "image" => ModelKind::Image,
                        _ => return None,
                    };
                    let mut info = model(provider, id, m.get("display_name").and_then(Value::as_str), kind);
                    let price = |k: &str| m.pointer(&format!("/pricing/{k}")).and_then(Value::as_f64).filter(|p| *p > 0.0);
                    info.price_in = price("input");
                    info.price_out = price("output");
                    info.context_length = m.get("context_length").and_then(Value::as_u64).filter(|c| *c > 0);
                    info.created = m.get("created").and_then(Value::as_i64).unwrap_or(0);
                    Some(info)
                })
                .collect::<Vec<_>>()
        }
        Provider::OpenAI | Provider::Xai | Provider::Gemini => {
            let v = get_json(provider, &key, format!("{base}/models")).await?;
            let list = v.get("data").and_then(Value::as_array).ok_or("Unexpected model list")?;
            list.iter()
                .filter_map(|m| {
                    let raw = m.get("id")?.as_str()?;
                    let id = raw.trim_start_matches("models/");
                    let l = id.to_lowercase();
                    let kind = match provider {
                        Provider::OpenAI => {
                            if l.starts_with("gpt-image") || l == "dall-e-3" {
                                ModelKind::Image
                            } else if (l.starts_with("gpt-") || l.starts_with("chatgpt") || l.starts_with("o3") || l.starts_with("o4"))
                                && ![
                                    "audio", "realtime", "tts", "transcribe", "search", "instruct", "codex", "-pro",
                                    "deep-research", "embedding", "moderation", "computer-use", "image", "live",
                                    "healthcare",
                                ]
                                .iter()
                                .any(|x| l.contains(x))
                            {
                                ModelKind::Chat
                            } else {
                                return None;
                            }
                        }
                        Provider::Xai => {
                            if !l.starts_with("grok") || l.contains("video") {
                                return None;
                            } else if l.contains("image") || l.contains("imagine") {
                                ModelKind::Image
                            } else {
                                ModelKind::Chat
                            }
                        }
                        _ => {
                            if !l.starts_with("gemini")
                                || [
                                    "embedding", "tts", "live", "audio", "aqa", "image", "native", "robotics", "computer",
                                    "transcribe", "omni", "decision", "customtools", "banana", "veo", "lyria",
                                    "argon", // retired: routes to Carbon
                                ]
                                    .iter()
                                    .any(|x| l.contains(x))
                            {
                                return None;
                            }
                            ModelKind::Chat
                        }
                    };
                    if has_date_snapshot(id) {
                        return None;
                    }
                    let mut info = model(provider, id, m.get("display_name").and_then(Value::as_str), kind);
                    info.created = m.get("created").and_then(Value::as_i64).unwrap_or(0);
                    Some(info)
                })
                .collect()
        }
        Provider::Anthropic => {
            let mut out = Vec::new();
            let mut after: Option<String> = None;
            loop {
                let mut url = format!("{base}/models?limit=100");
                if let Some(a) = &after {
                    url.push_str(&format!("&after_id={a}"));
                }
                let v = get_json(provider, &key, url).await?;
                for m in v.get("data").and_then(Value::as_array).into_iter().flatten() {
                    let Some(id) = m.get("id").and_then(Value::as_str) else { continue };
                    let mut info = model(provider, id, m.get("display_name").and_then(Value::as_str), ModelKind::Chat);
                    info.vision = m
                        .pointer("/capabilities/image_input/supported")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    info.context_length = m.get("max_input_tokens").and_then(Value::as_u64);
                    info.max_output = m.get("max_tokens").and_then(Value::as_u64);
                    info.created = m
                        .get("created_at")
                        .and_then(Value::as_str)
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|t| t.timestamp())
                        .unwrap_or(0);
                    out.push(info);
                }
                if v.get("has_more").and_then(Value::as_bool) != Some(true) {
                    break;
                }
                after = v.get("last_id").and_then(Value::as_str).map(str::to_string);
                if after.is_none() {
                    break;
                }
            }
            out
        }
    };
    models.dedup_by(|a, b| a.id == b.id);
    Ok(models)
}

/// Checks which Together models are usable on this account without running
/// them: an empty request fails validation on serverless models, and fails
/// with an access error on models that need a dedicated endpoint.
pub async fn check_together_access(key: String, models: Vec<(String, ModelKind)>) -> Vec<(String, bool)> {
    let base = base_url(Provider::Together);
    futures::stream::iter(models)
        .map(|(id, kind)| {
            let (key, base) = (key.clone(), base.clone());
            async move {
                let req = match kind {
                    ModelKind::Chat => CLIENT
                        .post(format!("{base}/chat/completions"))
                        .json(&json!({ "model": id, "messages": [] })),
                    ModelKind::Image => CLIENT
                        .post(format!("{base}/images/generations"))
                        .json(&json!({ "model": id, "prompt": "", "width": -1 })),
                };
                let resp = req.bearer_auth(key.trim()).timeout(Duration::from_secs(20)).send().await.ok()?;
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                if status.is_success() {
                    return Some((id, true));
                }
                let msg = error_message(Provider::Together, status, &body);
                if status == reqwest::StatusCode::UNAUTHORIZED || status.as_u16() == 429 || status.is_server_error() {
                    return None; // inconclusive
                }
                Some((id, !(is_access_error(&msg) || status == reqwest::StatusCode::NOT_FOUND)))
            }
        })
        .buffer_unordered(16)
        .filter_map(|r| async move { r })
        .collect()
        .await
}

// ---------- Chat ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub role: Role,
    pub text: String,
    pub images: Vec<PathBuf>,
}

/// A provider-neutral chat request.
#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub system: String,
    pub turns: Vec<Turn>,
    /// Output cap; None uses a sensible default per provider.
    pub max_tokens: Option<u64>,
    /// Thinking effort, for models that take one.
    pub effort: Option<Effort>,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Delta(String),
    /// Tokens in and out for the whole reply, sent just before Done when the provider reports them.
    Usage(u64, u64),
    Done,
    Failed(String),
}

fn image_parts(path: &Path) -> Option<(String, String)> {
    let bytes = std::fs::read(path).ok()?;
    let mime = match image::guess_format(&bytes).ok()? {
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::WebP => "image/webp",
        image::ImageFormat::Gif => "image/gif",
        _ => "image/jpeg",
    };
    Some((mime.to_string(), base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn openai_body(provider: Provider, model: &str, req: &ChatRequest) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": req.system })];
    for t in &req.turns {
        let role = if t.role == Role::User { "user" } else { "assistant" };
        let images: Vec<_> = t.images.iter().filter_map(|p| image_parts(p)).collect();
        if images.is_empty() {
            messages.push(json!({ "role": role, "content": t.text }));
        } else {
            let mut parts = vec![json!({ "type": "text", "text": t.text })];
            parts.extend(images.into_iter().map(|(mime, data)| {
                json!({ "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{data}") } })
            }));
            messages.push(json!({ "role": role, "content": parts }));
        }
    }
    let mut body = json!({ "model": model, "messages": messages, "stream": true });
    if let Some(effort) = req.effort {
        let value = match (provider, effort) {
            (_, Effort::Low) => "low",
            (_, Effort::Medium) => "medium",
            (_, Effort::High) => "high",
            // Gemini 4 Carbon tops out at "high".
            (Provider::Gemini, Effort::Max) if model.contains("carbon") => "high",
            // xAI's levels stop at "high".
            (Provider::Xai, Effort::Max) => "high",
            (_, Effort::Max) => "xhigh",
        };
        body["reasoning_effort"] = json!(value);
    }
    // Ask for token counts at the end of the stream.
    body["stream_options"] = json!({ "include_usage": true });
    if provider == Provider::OpenAI {
        // Reasoning models spend part of this budget thinking.
        body["max_completion_tokens"] = json!(req.max_tokens.map_or(8192, |t| t.max(2000)));
    } else {
        body["max_tokens"] = json!(req.max_tokens.unwrap_or(4096));
    }
    body
}

/// Models that get Anthropic's server-side refusal fallback.
fn anthropic_fallback(model: &str) -> bool {
    ["claude-fable-5-2", "claude-fable-5-1", "claude-opus-5-5", "claude-opus-5", "claude-sonnet-5-5"].contains(&model)
}

fn anthropic_body(model: &str, req: &ChatRequest) -> Value {
    let mut messages: Vec<Value> = Vec::new();
    if req.turns.first().is_some_and(|t| t.role == Role::Assistant) {
        messages.push(json!({ "role": "user", "content": "(The conversation so far:)" }));
    }
    for t in &req.turns {
        let role = if t.role == Role::User { "user" } else { "assistant" };
        let mut content: Vec<Value> = t
            .images
            .iter()
            .filter_map(|p| image_parts(p))
            .map(|(mime, data)| json!({ "type": "image", "source": { "type": "base64", "media_type": mime, "data": data } }))
            .collect();
        content.push(json!({ "type": "text", "text": t.text }));
        messages.push(json!({ "role": role, "content": content }));
    }
    let mut body = json!({
        "model": model,
        "max_tokens": req.max_tokens.unwrap_or(16000),
        "system": req.system,
        "messages": messages,
        "stream": true,
    });
    if anthropic_fallback(model) {
        body["fallbacks"] = json!("default");
    }
    if let Some(effort) = req.effort {
        let value = match effort {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Max => "max",
        };
        body["output_config"] = json!({ "effort": value });
    }
    body
}

/// Streams a chat reply token by token from any provider.
pub fn stream_chat(provider: Provider, key: String, model: String, req: ChatRequest) -> impl Stream<Item = StreamEvent> {
    iced::stream::channel(64, async move |mut tx: mpsc::Sender<StreamEvent>| {
        let base = base_url(provider);
        let request = if provider == Provider::Anthropic {
            let mut r = authed(provider, CLIENT.post(format!("{base}/messages")), &key).json(&anthropic_body(&model, &req));
            if anthropic_fallback(&model) {
                r = r.header("anthropic-beta", "server-side-fallback-2026-07-01");
            }
            r
        } else {
            authed(provider, CLIENT.post(format!("{base}/chat/completions")), &key).json(&openai_body(provider, &model, &req))
        };
        let resp = match request.send().await {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(StreamEvent::Failed(format!("Couldn't reach {}: {e}", provider.label()))).await;
                return;
            }
        };
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            let _ = tx.send(StreamEvent::Failed(error_message(provider, status, &text))).await;
            return;
        }

        let mut bytes = resp.bytes_stream();
        let mut buffer: Vec<u8> = Vec::new();
        let mut usage = (0u64, 0u64);
        macro_rules! done {
            () => {{
                if usage != (0, 0) {
                    let _ = tx.send(StreamEvent::Usage(usage.0, usage.1)).await;
                }
                let _ = tx.send(StreamEvent::Done).await;
            }};
        }
        while let Some(chunk) = bytes.next().await {
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(StreamEvent::Failed(format!("Connection dropped: {e}"))).await;
                    return;
                }
            };
            buffer.extend_from_slice(&chunk);
            while let Some(pos) = buffer.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buffer.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line);
                let Some(data) = line.trim().strip_prefix("data:") else { continue };
                let data = data.trim();
                if data == "[DONE]" {
                    done!();
                    return;
                }
                let Ok(event) = serde_json::from_str::<Value>(data) else { continue };
                read_usage(provider, &event, &mut usage);
                if let Some(err) = event.get("error").filter(|e| !e.is_null()) {
                    let msg = err
                        .get("message")
                        .and_then(Value::as_str)
                        .or_else(|| err.as_str())
                        .unwrap_or("The model returned an error")
                        .to_string();
                    let _ = tx.send(StreamEvent::Failed(msg)).await;
                    return;
                }
                let delta = if provider == Provider::Anthropic {
                    match event.get("type").and_then(Value::as_str) {
                        Some("content_block_delta") if event.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") => {
                            event.pointer("/delta/text").and_then(Value::as_str)
                        }
                        Some("message_delta") => {
                            if event.pointer("/delta/stop_reason").and_then(Value::as_str) == Some("refusal") {
                                let _ = tx.send(StreamEvent::Failed("Claude declined to respond to this message.".into())).await;
                                return;
                            }
                            None
                        }
                        Some("message_stop") => {
                            done!();
                            return;
                        }
                        _ => None,
                    }
                } else {
                    // Debugging aid for odd replies: how the stream ended and anything that isn't text.
                    if std::env::var("CONSORTIUM_DEBUG_STREAM").is_ok() {
                        if let Some(r) = event.pointer("/choices/0/finish_reason").filter(|v| !v.is_null()) {
                            eprintln!("[stream] finish_reason {r}");
                        }
                        if let Some(d) = event.pointer("/choices/0/delta").and_then(Value::as_object) {
                            let other: Vec<&String> = d.keys().filter(|k| !matches!(k.as_str(), "content" | "role")).collect();
                            if !other.is_empty() && std::env::var("CONSORTIUM_DEBUG_STREAM").as_deref() != Ok("reasoning") {
                                eprintln!("[stream] delta has {other:?}");
                            }
                            if std::env::var("CONSORTIUM_DEBUG_STREAM").as_deref() == Ok("reasoning")
                                && let Some(r) = d.get("reasoning_content").and_then(Value::as_str)
                            {
                                eprint!("{r}");
                            }
                        }
                    }
                    event.pointer("/choices/0/delta/content").and_then(Value::as_str)
                };
                if let Some(delta) = delta
                    && !delta.is_empty()
                    && tx.send(StreamEvent::Delta(delta.to_string())).await.is_err()
                {
                    return;
                }
            }
        }
        done!();
    })
}

/// Picks token counts out of a stream event; keeps the largest seen, since some providers repeat
/// running totals. Anthropic: input at message_start (cached input included), output at message_delta.
/// OpenAI-style: a final `usage` object.
fn read_usage(provider: Provider, event: &Value, usage: &mut (u64, u64)) {
    let n = |p: &str| event.pointer(p).and_then(Value::as_u64).unwrap_or(0);
    let (input, output) = if provider == Provider::Anthropic {
        (
            n("/message/usage/input_tokens")
                + n("/message/usage/cache_creation_input_tokens")
                + n("/message/usage/cache_read_input_tokens"),
            n("/usage/output_tokens").max(n("/message/usage/output_tokens")),
        )
    } else {
        (n("/usage/prompt_tokens"), n("/usage/completion_tokens"))
    };
    usage.0 = usage.0.max(input);
    usage.1 = usage.1.max(output);
}

/// A single short completion (used for chat titles).
pub async fn complete(provider: Provider, key: String, model: String, req: ChatRequest) -> Result<String, String> {
    let mut text = String::new();
    let mut stream = std::pin::pin!(stream_chat(provider, key, model, req));
    while let Some(event) = stream.next().await {
        match event {
            StreamEvent::Delta(d) => {
                text.push_str(&d);
                if text.len() > 600 {
                    break;
                }
            }
            StreamEvent::Usage(..) => {}
            StreamEvent::Done => break,
            StreamEvent::Failed(e) => return Err(e),
        }
    }
    Ok(text)
}

// ---------- Images ----------

/// Generates one image and returns its encoded bytes.
pub async fn generate_image(provider: Provider, key: String, model: String, prompt: String) -> Result<Vec<u8>, String> {
    let body = match provider {
        Provider::Together => json!({
            // No "n": some models (Nano Banana) reject it, and 1 is the default.
            "model": model, "prompt": prompt, "width": 1024, "height": 1024, "response_format": "base64",
        }),
        Provider::OpenAI if model.starts_with("dall-e") => json!({
            "model": model, "prompt": prompt, "n": 1, "size": "1024x1024", "response_format": "b64_json",
        }),
        Provider::OpenAI => json!({ "model": model, "prompt": prompt, "n": 1, "size": "1024x1024" }),
        _ => json!({ "model": model, "prompt": prompt, "n": 1, "response_format": "b64_json" }),
    };
    let resp = authed(provider, CLIENT.post(format!("{}/images/generations", base_url(provider))), &key)
        .timeout(Duration::from_secs(240))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach {}: {e}", provider.label()))?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(error_message(provider, status, &text));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let item = v.pointer("/data/0").ok_or("No image in response")?;
    if let Some(b64) = item.get("b64_json").and_then(Value::as_str) {
        return base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("Bad image data: {e}"));
    }
    if let Some(url) = item.get("url").and_then(Value::as_str) {
        let bytes = CLIENT
            .get(url)
            .timeout(Duration::from_secs(60))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("Couldn't download image: {e}"))?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        return Ok(bytes.to_vec());
    }
    Err("No image in response".into())
}

#[cfg(test)]
mod live {
    use super::*;

    /// cargo test live_together -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_together() {
        let settings = crate::data::Store::open().load_settings();
        let key = settings.together_key.clone();
        let models = list_models(Provider::Together, key.clone()).await.unwrap();
        let todo: Vec<_> = models.iter().map(|m| (m.id.clone(), m.kind)).collect();
        let t = std::time::Instant::now();
        let results = check_together_access(key, todo).await;
        let ok: std::collections::BTreeSet<_> = results.iter().filter(|r| r.1).map(|r| r.0.clone()).collect();
        println!("{} models, {} checked, {} usable in {:?}", models.len(), results.len(), ok.len(), t.elapsed());
        for m in models.iter().filter(|m| ok.contains(&m.id)) {
            println!("  {:?} {:<28} {}", m.kind, m.full_name(), m.id);
        }
    }
}

#[cfg(test)]
mod live_images {
    use super::*;

    /// OUT=dir cargo test live_image_makers -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_image_makers() {
        let s = crate::data::Store::open().load_settings();
        let out = std::path::PathBuf::from(std::env::var("OUT").unwrap());
        let prompt = "A red bicycle leaning against a bright yellow wall, with the word CONSORTIUM painted on the wall in blue letters".to_string();
        let jobs = [
            ("nano-banana", Provider::Together, "google/gemini-3-pro-image"),
            ("nano-banana-3.1", Provider::Together, "google/flash-image-3.1"),
        ];
        let runs = jobs.iter().map(|(name, p, model)| {
            let key = s.key(*p).to_string();
            let (prompt, out) = (prompt.clone(), out.clone());
            async move {
                let t = std::time::Instant::now();
                match generate_image(*p, key, model.to_string(), prompt).await {
                    Ok(bytes) => {
                        let fmt = image::guess_format(&bytes).map(|f| format!("{f:?}")).unwrap_or("?".into());
                        let dims = image::load_from_memory(&bytes).map(|i| format!("{}x{}", i.width(), i.height())).unwrap_or("?".into());
                        std::fs::write(out.join(format!("{name}.png")), &bytes).unwrap();
                        println!("{name}: OK {fmt} {dims} {} KB in {:?}", bytes.len() / 1024, t.elapsed());
                    }
                    Err(e) => println!("{name}: FAILED {e}"),
                }
            }
        });
        futures::future::join_all(runs).await;
    }
}

#[cfg(test)]
mod usage {
    use super::*;

    /// cargo test live_usage -- --ignored --nocapture
    /// One tiny streamed reply per provider with a key: prints the token counts it reported.
    #[tokio::test]
    #[ignore]
    async fn live_usage() {
        use futures::StreamExt;
        let s = crate::data::Store::open().load_settings();
        for provider in [Provider::OpenAI, Provider::Xai, Provider::Anthropic, Provider::Gemini, Provider::Together] {
            let key = s.key(provider).to_string();
            if key.is_empty() {
                println!("{provider:?}: no key");
                continue;
            }
            let models = list_models(provider, key.clone()).await.unwrap_or_default();
            let want = std::env::var(format!("{provider:?}").to_uppercase()).ok();
            let Some(m) = models
                .iter()
                .filter(|m| m.kind == crate::data::ModelKind::Chat)
                .find(|m| want.as_deref().is_none_or(|w| m.id == w))
            else {
                println!("{provider:?}: no chat model");
                continue;
            };
            let req = ChatRequest {
                system: "Reply with one word.".into(),
                turns: vec![Turn { role: Role::User, text: "Say hi.".into(), images: vec![] }],
                max_tokens: Some(2000),
                effort: None,
            };
            let mut events = std::pin::pin!(stream_chat(provider, key, m.id.clone(), req));
            let (mut text, mut usage, mut err) = (String::new(), None, None);
            while let Some(e) = events.next().await {
                match e {
                    StreamEvent::Delta(d) => text.push_str(&d),
                    StreamEvent::Usage(i, o) => usage = Some((i, o)),
                    StreamEvent::Done => break,
                    StreamEvent::Failed(e) => { err = Some(e); break }
                }
            }
            println!("{provider:?} {}: {:?} usage {usage:?} err {err:?}", m.id, text.trim());
        }
    }

    #[test]
    fn reads_token_counts() {
        let mut u = (0, 0);
        read_usage(Provider::Anthropic, &json!({"type":"message_start","message":{"usage":{"input_tokens":100,"cache_read_input_tokens":900,"output_tokens":1}}}), &mut u);
        read_usage(Provider::Anthropic, &json!({"type":"message_delta","usage":{"output_tokens":250}}), &mut u);
        assert_eq!(u, (1000, 250));
        let mut u = (0, 0);
        read_usage(Provider::OpenAI, &json!({"choices":[{"delta":{"content":"hi"}}],"usage":null}), &mut u);
        read_usage(Provider::Xai, &json!({"choices":[],"usage":{"prompt_tokens":1200,"completion_tokens":340}}), &mut u);
        assert_eq!(u, (1200, 340));
    }
}
