//! App data: settings, chats, models, and on-disk persistence.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

// ---------- Providers & models ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default, PartialOrd, Ord)]
pub enum Provider {
    #[default]
    Together,
    OpenAI,
    Gemini,
    Xai,
    Anthropic,
}

impl Provider {
    pub const ALL: [Provider; 5] =
        [Provider::Together, Provider::OpenAI, Provider::Anthropic, Provider::Gemini, Provider::Xai];

    pub fn label(self) -> &'static str {
        match self {
            Provider::Together => "Together AI",
            Provider::OpenAI => "OpenAI",
            Provider::Gemini => "Google Gemini",
            Provider::Xai => "xAI",
            Provider::Anthropic => "Anthropic",
        }
    }

    pub fn models_hint(self) -> &'static str {
        match self {
            Provider::Together => "Kimi, DeepSeek, Qwen, GLM, Nano Banana and more",
            Provider::OpenAI => "ChatGPT and GPT Image",
            Provider::Gemini => "Gemini",
            Provider::Xai => "Grok",
            Provider::Anthropic => "Claude",
        }
    }

    pub fn key_url(self) -> &'static str {
        match self {
            Provider::Together => "https://api.together.ai/settings/api-keys",
            Provider::OpenAI => "https://platform.openai.com/api-keys",
            Provider::Gemini => "https://aistudio.google.com/apikey",
            Provider::Xai => "https://console.x.ai",
            Provider::Anthropic => "https://platform.claude.com/settings/keys",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Provider::Together => "together",
            Provider::OpenAI => "openai",
            Provider::Gemini => "gemini",
            Provider::Xai => "xai",
            Provider::Anthropic => "anthropic",
        }
    }

    pub fn from_slug(s: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.slug() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModelKind {
    #[default]
    Chat,
    Image,
}

#[derive(Debug, Clone)]
pub struct ModelInfo {
    pub provider: Provider,
    pub id: String,
    /// Simple family name, e.g. "Claude", "ChatGPT", "Kimi".
    pub family: String,
    /// What distinguishes it within the family, e.g. "Opus 5.5", "K3".
    pub variant: String,
    pub kind: ModelKind,
    pub vision: bool,
    pub context_length: Option<u64>,
    /// USD per 1M tokens.
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
    /// Largest reply the model can write, when the provider says.
    pub max_output: Option<u64>,
    /// Unix seconds, when known — used to find the newest models.
    pub created: i64,
}

impl ModelInfo {
    /// Unique across providers: "provider:model-id".
    pub fn key(&self) -> String {
        model_key(self.provider, &self.id)
    }

    pub fn full_name(&self) -> String {
        if self.variant.is_empty() { self.family.clone() } else { format!("{} {}", self.family, self.variant) }
    }
}

pub fn model_key(provider: Provider, id: &str) -> String {
    format!("{}:{}", provider.slug(), id)
}

/// Splits "provider:id"; keys without a known prefix are Together model ids.
pub fn split_key(key: &str) -> (Provider, String) {
    if let Some((p, id)) = key.split_once(':')
        && let Some(provider) = Provider::from_slug(p)
    {
        return (provider, id.to_string());
    }
    (Provider::Together, key.to_string())
}

/// Heuristic: does this model accept image input?
pub fn is_vision_model(provider: Provider, id: &str) -> bool {
    let id = id.to_lowercase();
    match provider {
        Provider::Anthropic | Provider::Gemini => true,
        Provider::OpenAI => !id.contains("gpt-3.5") && !id.contains("gpt-oss") && !id.starts_with("o1-mini") && !id.starts_with("o3-mini"),
        Provider::Xai => id.contains("vision") || !id.starts_with("grok-2") && !id.starts_with("grok-3"),
        Provider::Together => [
            "vision", "-vl", "vl-", "llama-4", "gemma-3", "gemma-4", "pixtral", "glm-4.5v", "glm-4.6v",
            "qwen3-vl", "qwen2.5-vl", "qwen3.5", "qwen4", "kimi-k2.5", "kimi-k2.6", "kimi-k3", "mistral-small-3.1",
            "mistral-small-3.2", "minimax-m3",
            // Checked with a real image, Dec 2026. GLM 5.3 can't see images.
            "deepseek-v4", "muse-spark",
        ]
        .iter()
        .any(|needle| id.contains(needle)),
    }
}

/// (family, family color index) recognised from a model id.
const FAMILIES: &[(&str, &str, usize)] = &[
    ("gpt-image", "GPT Image", 1),
    ("dall-e", "DALL·E", 1),
    ("gpt-oss", "GPT-OSS", 1),
    ("chatgpt", "ChatGPT", 1),
    ("gpt", "ChatGPT", 1),
    ("flash-image", "Nano Banana", 3),
    ("gemini-3-pro-image", "Nano Banana", 3),
    ("imagen", "Imagen", 3),
    ("gemini", "Gemini", 3),
    ("gemma", "Gemma", 3),
    ("qwen-image", "Qwen Image", 4),
    ("claude", "Claude", 2),
    ("grok", "Grok", 9),
    ("kimi", "Kimi", 7),
    ("deepseek", "DeepSeek", 0),
    ("qwen", "Qwen", 4),
    ("llama", "Llama", 5),
    ("ministral", "Mistral", 8),
    ("magistral", "Mistral", 8),
    ("devstral", "Mistral", 8),
    ("mistral", "Mistral", 8),
    ("mixtral", "Mistral", 8),
    ("glm", "GLM", 6),
    ("minimax", "MiniMax", 4),
    ("flux", "FLUX", 6),
    ("seedream", "Seedream", 5),
    ("ideogram", "Ideogram", 8),
    ("stable-diffusion", "Stable Diffusion", 7),
    ("wan2", "Wan", 0),
    ("nemotron", "Nemotron", 9),
    ("muse-", "Muse", 0),
    ("hy4", "Hunyuan", 4),
    ("step-", "Step", 6),
];

/// Rough "how flagship is this" score: newer versions first, then tier.
pub fn rank(m: &ModelInfo) -> f64 {
    let v = m.variant.to_lowercase();
    let mut version = 0.0;
    let mut chars = v.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c.is_ascii_digit() {
            let end = v[i..].find(|ch: char| !ch.is_ascii_digit() && ch != '.').map_or(v.len(), |e| i + e);
            version = v[i..end].trim_end_matches('.').parse::<f64>().unwrap_or(0.0);
            break;
        }
    }
    let tier = |w: &str| v.split([' ', '-']).any(|x| x == w);
    let bonus = if tier("astra") || tier("carbon") || tier("spark") {
        3.0
    } else if tier("opus") || tier("pro") || tier("max") || tier("ultra") {
        2.0
    } else if tier("sonnet") || tier("plus") || tier("sol") || tier("neon") {
        1.0
    } else if tier("terra") || tier("hydrogen") {
        -1.0
    } else if tier("luna") {
        -2.0
    } else if tier("nano") || tier("lite") {
        -3.0
    } else if tier("mini") || tier("haiku") || tier("flash") || tier("small") || tier("fast") {
        -1.0
    } else {
        0.0
    };
    version * 10.0 + bonus
}

pub fn family_color(family: &str) -> Option<usize> {
    FAMILIES.iter().find(|(_, f, _)| *f == family).map(|(_, _, c)| *c)
}

/// Turns ids like `moonshotai/Kimi-K3.1-Pro` into ("Kimi", "K3.1 Pro") and
/// `claude-opus-5-5` into ("Claude", "Opus 5.5").
pub fn simple_name(provider: Provider, id: &str, display_name: Option<&str>) -> (String, String) {
    let tail = id.rsplit('/').next().unwrap_or(id);
    let lower = tail.to_lowercase();
    let lower = if provider == Provider::OpenAI && (lower.starts_with("o1") || lower.starts_with("o3") || lower.starts_with("o4")) {
        format!("gpt-{lower}")
    } else {
        lower
    };
    let family = FAMILIES
        .iter()
        .find(|(needle, _, _)| lower.contains(needle))
        .map(|(_, f, _)| f.to_string());

    let source = display_name.filter(|d| !d.trim().is_empty()).unwrap_or(tail);
    let family = family.unwrap_or_else(|| {
        source.split(|c: char| c == ' ' || c == '-' || c == '_').next().unwrap_or(source).to_string()
    });

    // Variant: the id's words minus the family, vendor words and packaging noise.
    let noise = [
        "instruct", "turbo", "fp8", "fp4", "nvfp4", "chat", "hf", "reference", "free", "it", "bf16", "awq",
        "128e", "16e", "original", "preview", "latest", "exp", "model", "meta", "openai", "google", "moonshotai",
        "anthropic", "xai",
    ];
    let family_words: Vec<String> = family.to_lowercase().split([' ', '-']).map(str::to_string).collect();
    let mut words: Vec<String> = Vec::new();
    for raw in tail.split(['-', '_', ' ']) {
        let w = raw.to_lowercase();
        if w.is_empty()
            || noise.contains(&w.as_str())
            || family_words.contains(&w)
            || w == "gpt"
            || w == "image" && (family.contains("Image") || family == "Nano Banana")
            || family == "Nano Banana" && (w == "flash" || w == "gemini")
            || (w.len() == 8 && w.chars().all(|c| c.is_ascii_digit()))
            || (w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()) && words.len() > 1)
        {
            continue;
        }
        let fam = family.to_lowercase().replace(' ', "");
        let raw = if w.len() > fam.len() && w.starts_with(&fam) { raw[fam.len()..].trim_start_matches('.') } else { raw };
        if raw.is_empty() {
            continue;
        }
        let size = raw.to_lowercase();
        let is_size = (size.ends_with('b') || size.ends_with('m'))
            && size.len() > 1
            && size.trim_start_matches('a')[..size.trim_start_matches('a').len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
            && size.chars().any(|c| c.is_ascii_digit());
        if is_size {
            continue;
        }
        words.push(raw.to_string());
    }
    // claude-opus-5-5 → "Opus 5.5": join adjacent single digits with dots.
    let mut merged: Vec<String> = Vec::new();
    for w in words {
        if let Some(last) = merged.last_mut()
            && w.len() <= 2
            && w.chars().all(|c| c.is_ascii_digit())
            && last.chars().last().is_some_and(|c| c.is_ascii_digit())
            && last.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            last.push('.');
            last.push_str(&w);
            continue;
        }
        merged.push(w);
    }
    let variant = merged
        .into_iter()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if w.chars().all(|ch| ch.is_ascii_lowercase()) => f.to_uppercase().collect::<String>() + c.as_str(),
                _ => w,
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    (family, variant)
}

/// How hard a reasoning model thinks before answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
    Max,
}

impl Effort {
    pub fn label(self) -> &'static str {
        match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
            Effort::Max => "Max",
        }
    }

    pub fn next(self) -> Effort {
        match self {
            Effort::Low => Effort::Medium,
            Effort::Medium => Effort::High,
            Effort::High => Effort::Max,
            Effort::Max => Effort::Low,
        }
    }
}

/// Providers whose APIs take an effort setting for reasoning models.
pub fn supports_effort(provider: Provider, kind: ModelKind, model_id: &str) -> bool {
    kind == ModelKind::Chat
        && matches!(provider, Provider::OpenAI | Provider::Anthropic | Provider::Gemini | Provider::Xai)
        && {
            let (family, variant) = simple_name(provider, model_id, None);
            let probe = ModelInfo {
                provider,
                id: model_id.to_string(),
                family,
                variant,
                kind,
                vision: false,
                context_length: None,
                price_in: None,
                price_out: None,
                max_output: None,
                created: 0,
            };
            capabilities(&probe).contains(&Capability::Reasoning)
        }
}

/// What a model can do, shown as tags in the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    MakesImages,
    SeesImages,
    Reasoning,
    Coding,
    Fast,
    LongContext,
}

impl Capability {
    pub fn label(self) -> &'static str {
        match self {
            Capability::MakesImages => "Makes images",
            Capability::SeesImages => "Sees images",
            Capability::Reasoning => "Thinks deeply",
            Capability::Coding => "Coding",
            Capability::Fast => "Fast",
            Capability::LongContext => "Long memory",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Capability::MakesImages => "Creates pictures when you ask for one",
            Capability::SeesImages => "Can look at images you attach",
            Capability::Reasoning => "Reasons step by step before answering — better at hard problems",
            Capability::Coding => "Tuned for writing and fixing code",
            Capability::Fast => "Quick, lighter-weight replies",
            Capability::LongContext => "Remembers very long conversations and documents",
        }
    }
}

pub fn capabilities(m: &ModelInfo) -> Vec<Capability> {
    let id = m.id.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| id.contains(w));
    let mut caps = Vec::new();
    if m.kind == ModelKind::Image {
        caps.push(Capability::MakesImages);
        return caps;
    }
    if m.vision {
        caps.push(Capability::SeesImages);
    }
    let version = rank(m) / 10.0;
    let reasoning = !has(&["non-reasoning", "instruct-2507"])
        && match m.provider {
            Provider::Anthropic => version >= 3.7,
            Provider::OpenAI => version >= 5.0 || has(&["o3", "o4"]) && !has(&["4o"]),
            Provider::Gemini => version >= 2.5,
            Provider::Xai => version >= 4.0 || has(&["mini"]),
            Provider::Together => has(&[
                "-r1", "thinking", "qwq", "reasoning", "kimi-k3", "kimi-k2.6", "glm-5", "minimax-m",
                "magistral", "deepseek-v4", "qwen4", "qwen3.7", "nemotron-3", "step-5", "gpt-oss",
            ]),
        };
    if reasoning {
        caps.push(Capability::Reasoning);
    }
    if has(&["code", "coder", "codex", "devstral"]) {
        caps.push(Capability::Coding);
    }
    if has(&["flash", "-mini", "haiku", "lite", "-nano", "fast", "small", "turbo", "terra", "luna", "hydrogen"]) {
        caps.push(Capability::Fast);
    }
    if m.context_length.is_some_and(|c| c >= 500_000) {
        caps.push(Capability::LongContext);
    }
    caps
}

/// Words that mark a model as a niche build rather than a flagship.
pub fn is_niche(id: &str) -> bool {
    let id = id.to_lowercase();
    [
        "lora", "ocr", "distill", "coder", "-code", "guard", "spot", "-fast", "embed", "tts", "audio", "realtime",
        "transcribe", "search", "moderation", "nano", "270m", "e2b", "e4b", "medgemma",
        "healthcare", "-base", "nemotron-nano",
    ]
    .iter()
    .any(|n| id.contains(n))
        || id.split(['-', '_', '/']).any(|t| {
            // Small models: a size token under 10B, like "8b" or "1.5b".
            t.strip_suffix('b').and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| n < 10.0)
        })
}

// ---------- Settings ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub user_name: String,
    pub user_bio: String,
    /// Together AI key (kept under its old name for existing installs).
    #[serde(rename = "api_key")]
    pub together_key: String,
    pub openai_key: String,
    pub gemini_key: String,
    pub xai_key: String,
    pub anthropic_key: String,
    pub dark: bool,
    pub onboarded: bool,
    /// Model keys ("provider:id") added to every new chat.
    pub default_models: Vec<String>,
    /// Together model id → usable on this account, from the last availability check.
    pub together_access: std::collections::BTreeMap<String, bool>,
    pub together_checked_at: i64,
    /// Model keys that failed with an access error at runtime.
    pub hidden_models: Vec<String>,
    /// Sidebar projects that group chats together.
    pub groups: Vec<Group>,
}

/// A sidebar project: a named folder of chats (shown as "Projects").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub open: bool,
}

impl Settings {
    pub fn key(&self, provider: Provider) -> &str {
        match provider {
            Provider::Together => &self.together_key,
            Provider::OpenAI => &self.openai_key,
            Provider::Gemini => &self.gemini_key,
            Provider::Xai => &self.xai_key,
            Provider::Anthropic => &self.anthropic_key,
        }
    }

    pub fn key_mut(&mut self, provider: Provider) -> &mut String {
        match provider {
            Provider::Together => &mut self.together_key,
            Provider::OpenAI => &mut self.openai_key,
            Provider::Gemini => &mut self.gemini_key,
            Provider::Xai => &mut self.xai_key,
            Provider::Anthropic => &mut self.anthropic_key,
        }
    }

    pub fn connected(&self) -> Vec<Provider> {
        Provider::ALL.into_iter().filter(|p| !self.key(*p).trim().is_empty()).collect()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            user_name: String::new(),
            user_bio: String::new(),
            together_key: String::new(),
            openai_key: String::new(),
            gemini_key: String::new(),
            xai_key: String::new(),
            anthropic_key: String::new(),
            dark: true,
            onboarded: false,
            default_models: Vec::new(),
            together_access: Default::default(),
            together_checked_at: 0,
            hidden_models: Vec::new(),
            groups: Vec::new(),
        }
    }
}

// ---------- Chats ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReplyMode {
    /// Every model answers at once.
    #[default]
    AllAtOnce,
    /// Models answer one after another, each seeing the previous replies.
    Roundtable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Participant {
    #[serde(default)]
    pub provider: Provider,
    #[serde(default)]
    pub effort: Effort,
    pub model_id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ModelKind,
    #[serde(default)]
    pub vision: bool,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub color: usize,
}

impl Participant {
    pub fn key(&self) -> String {
        model_key(self.provider, &self.model_id)
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Author {
    User,
    Model {
        #[serde(default)]
        provider: Provider,
        model_id: String,
        name: String,
        color: usize,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub author: Author,
    pub content: String,
    #[serde(default)]
    pub images: Vec<PathBuf>,
    pub timestamp: i64,
    #[serde(default)]
    pub error: bool,
    /// Still being written by a model (never persisted as true).
    #[serde(skip)]
    pub pending: bool,
    /// In Code mode: which step of the review loop this message is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    /// In Code mode: project files this reply wrote.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// In Code mode: what this reply looked up first ("Read src/main.rs").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looked: Vec<String>,
    /// In Code mode: what this reply said in earlier rounds, before it
    /// looked things up and carried on. Shown only; not sent to models.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<String>,
    /// In Code mode: a screenshot of the web page this reply built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot: Option<std::path::PathBuf>,
    /// In Code mode: how to undo this reply's file changes, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Its file changes were rolled back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    /// How long the reply took, from its start to its end (milliseconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    /// Tokens in and out over all the reply's rounds, when the provider reported them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<[u64; 2]>,
    /// Rough cost in US dollars, when the model's prices are known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
}

/// "850 tokens", "14k tokens", "1.2M tokens".
pub fn short_tokens(n: u64) -> String {
    match n {
        0..1000 => format!("{n} tokens"),
        1000..1_000_000 => format!("{}k tokens", (n + 500) / 1000),
        _ => format!("{:.1}M tokens", n as f64 / 1e6),
    }
}

/// "$0.012", "<$0.001".
pub fn short_cost(usd: f64) -> String {
    if usd < 0.001 { "<$0.001".into() } else if usd < 1.0 { format!("${usd:.3}") } else { format!("${usd:.2}") }
}

/// What tokens cost at per-million prices.
pub fn cost_of(tokens: [u64; 2], price_in: f64, price_out: f64) -> f64 {
    (tokens[0] as f64 * price_in + tokens[1] as f64 * price_out) / 1e6
}

/// A step's length for the chat: "8s", "2m 10s", "1h 4m".
pub fn short_duration(ms: u64) -> String {
    let s = (ms + 500) / 1000;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {}m", s / 3600, s % 3600 / 60),
    }
}

/// One file a reply changed, and how to put it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// Relative to the project folder.
    pub path: String,
    /// Where the earlier version was copied (relative to the project), or
    /// None if the reply created the file.
    pub backup: Option<String>,
    /// Where the version this reply wrote was copied, for its diff.
    #[serde(default)]
    pub after: Option<String>,
    #[serde(default)]
    pub added: u32,
    #[serde(default)]
    pub removed: u32,
}

/// Chat mode is a conversation; Code mode is a project the models check
/// each other's work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Workspace {
    #[default]
    Chat,
    Code,
}

/// Steps of the Code mode loop: the driver proposes, the others critique
/// independently, the driver answers each point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Plan,
    Critique,
    Approve,
    Response,
    Final,
    /// The driver writes the code.
    Build,
    /// A reviewer checks the code that was written.
    CodeReview,
    /// The driver fixes what the code review found.
    Fix,
    /// A reviewer says the code must not be kept as it is.
    Block,
    /// A reviewer writes acceptance tests from the plan, before the build.
    Tests,
    /// A reviewer finds the cause of a reported bug on its own, before the plan.
    Diagnosis,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Plan => "Plan",
            Stage::Critique => "Review",
            Stage::Approve => "Approves",
            Stage::Response => "Answers the review",
            Stage::Final => "Final plan",
            Stage::Build => "Build",
            Stage::CodeReview => "Code review",
            Stage::Fix => "Fixes",
            Stage::Block => "Blocks",
            Stage::Tests => "Acceptance tests",
            Stage::Diagnosis => "Diagnosis",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// The driver took someone's suggestion.
    Adopted,
    /// The driver kept its own approach over a suggestion.
    Kept,
    /// The human settled a disagreement.
    Chosen,
    /// Everyone approved the plan.
    Agreed,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Adopted => "Adopted",
            Verdict::Kept => "Kept",
            Verdict::Chosen => "You chose",
            Verdict::Agreed => "Agreed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub verdict: Verdict,
    pub text: String,
    /// Whose idea it was, if anyone's in particular.
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub why: String,
    pub at: i64,
    /// The message it was decided in, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// What a reviewer concentrates on, so several reviewers don't overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReviewRole {
    /// Everything: the only reviewer, or the human's choice.
    #[default]
    AllRound,
    /// Tries to break it: edge cases and hostile input, actually run.
    Breaker,
    Correctness,
    Experience,
    Tests,
    Security,
}

impl ReviewRole {
    pub const ALL: [ReviewRole; 6] = [
        ReviewRole::AllRound,
        ReviewRole::Breaker,
        ReviewRole::Correctness,
        ReviewRole::Experience,
        ReviewRole::Tests,
        ReviewRole::Security,
    ];
    /// The order roles are handed out when there are several reviewers.
    const ROTATION: [ReviewRole; 5] =
        [ReviewRole::Breaker, ReviewRole::Correctness, ReviewRole::Experience, ReviewRole::Tests, ReviewRole::Security];

    pub fn label(self) -> &'static str {
        match self {
            ReviewRole::AllRound => "All-round",
            ReviewRole::Breaker => "Breaker",
            ReviewRole::Correctness => "Correctness",
            ReviewRole::Experience => "Experience",
            ReviewRole::Tests => "Tests",
            ReviewRole::Security => "Security",
        }
    }

    /// What a reviewer in this role looks for, for its prompt.
    pub fn focus(self) -> &'static str {
        match self {
            ReviewRole::AllRound => "everything",
            ReviewRole::Breaker => {
                "breaking it: like a hostile tester, try boundary values, empty and huge input, wrong types, \
                 impossible values (negative sizes, dates that don't exist, temperatures below absolute zero) and, \
                 for a page, odd click orders. Actually try at least three such cases with RUN or PLAY before \
                 deciding, and report each one that misbehaves with the exact input"
            }
            ReviewRole::Correctness => {
                "correctness: does it run, is the logic right, are edge cases and errors handled, does it match the plan"
            }
            ReviewRole::Experience => {
                "the experience: what the person using it sees and does, whether it's clear, looks right, and does \
                 what they asked, including on first use and when something goes wrong"
            }
            ReviewRole::Tests => {
                "tests: are the important paths and edge cases tested, would the tests catch a real bug, and do \
                 they actually run"
            }
            ReviewRole::Security => {
                "security and data: unsafe input, injection, secrets in code, permissions, and anything that could \
                 lose or corrupt the user's data"
            }
        }
    }
}

impl std::fmt::Display for ReviewRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Where a reviewer's idea stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IdeaStatus {
    /// Pitched; the driver hasn't decided.
    #[default]
    Open,
    /// The driver is building it.
    Taken,
    /// Good, but not now.
    Later,
    /// The driver turned it down.
    Declined,
}

impl IdeaStatus {
    pub fn label(self) -> &'static str {
        match self {
            IdeaStatus::Open => "New",
            IdeaStatus::Taken => "Taken",
            IdeaStatus::Later => "For later",
            IdeaStatus::Declined => "Declined",
        }
    }
}

/// Something a reviewer thinks would make the project better, beyond the plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Idea {
    pub text: String,
    pub by: String,
    #[serde(default)]
    pub status: IdeaStatus,
    /// The driver's reason, when it declines or defers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// The message it was pitched in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    pub at: i64,
}

/// A disagreement the driver couldn't settle: the human picks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    /// (option, who argued for it)
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    #[serde(default)]
    pub folder: Option<PathBuf>,
    /// Participant key of the model that writes the plan and the code.
    #[serde(default)]
    pub driver: Option<String>,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default)]
    pub question: Option<Question>,
    /// Commands the human chose to "always allow" ("cargo test").
    #[serde(default)]
    pub allowed: Vec<String>,
    /// The driver's commit subject for the current request's latest build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_message: Option<String>,
    /// Roles the human gave reviewers (participant key → role); others get one by default.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub roles: std::collections::HashMap<String, ReviewRole>,
    /// The driver sized the current request as small: no plan review, a brief code review.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quick: bool,
    /// Ideas the reviewers pitched, in order; numbered from 1 for the models.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ideas: Vec<Idea>,
    /// Reviewers still blocking the code after the fix rounds: (who, why).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub mode: ReplyMode,
    pub participants: Vec<Participant>,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub workspace: Workspace,
    #[serde(default)]
    pub project: Project,
    /// The sidebar project this chat is filed under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

impl Chat {
    /// The Code mode driver: the chosen one if it's still in the chat and
    /// switched on, else the first switched-on chat model.
    pub fn driver(&self) -> Option<&Participant> {
        let on = |p: &&Participant| p.enabled && p.kind == ModelKind::Chat;
        self.project
            .driver
            .as_ref()
            .and_then(|k| self.participants.iter().filter(on).find(|p| &p.key() == k))
            .or_else(|| self.participants.iter().find(on))
    }

    /// A reviewer's role: the human's choice, else all-round when it's the only
    /// reviewer, else handed out in turn.
    pub fn role_of(&self, key: &str) -> ReviewRole {
        if let Some(role) = self.project.roles.get(key) {
            return *role;
        }
        let reviewers = self.reviewers();
        if reviewers.len() < 2 {
            return ReviewRole::AllRound;
        }
        // Roles the human already handed out are skipped in the rotation.
        let taken: Vec<ReviewRole> = reviewers.iter().filter_map(|p| self.project.roles.get(&p.key()).copied()).collect();
        let mut free = ReviewRole::ROTATION.iter().copied().filter(|r| !taken.contains(r)).cycle();
        reviewers
            .iter()
            .filter(|p| !self.project.roles.contains_key(&p.key()))
            .map(|p| (p.key(), free.next().unwrap_or(ReviewRole::AllRound)))
            .find(|(k, _)| k == key)
            .map_or(ReviewRole::AllRound, |(_, role)| role)
    }

    pub fn reviewers(&self) -> Vec<&Participant> {
        let driver = self.driver().map(|d| d.key());
        self.participants
            .iter()
            .filter(|p| p.enabled && p.kind == ModelKind::Chat && Some(p.key()) != driver)
            .collect()
    }
}

pub const NEW_CHAT_TITLE: &str = "New chat";

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl Chat {
    pub fn new(participants: Vec<Participant>) -> Self {
        let t = now();
        Self {
            id: new_id(),
            title: NEW_CHAT_TITLE.into(),
            created_at: t,
            updated_at: t,
            pinned: false,
            mode: ReplyMode::AllAtOnce,
            participants,
            messages: Vec::new(),
            workspace: Workspace::Chat,
            project: Project::default(),
            group: None,
        }
    }
}

/// Gives every participant a short, unique name: just the family ("Claude")
/// unless two share a family, then with the variant ("Claude Opus 5.5").
pub fn assign_names(participants: &mut [Participant], models: &[ModelInfo]) {
    let info: Vec<(String, String)> = participants
        .iter()
        .map(|p| match models.iter().find(|m| m.provider == p.provider && m.id == p.model_id) {
            Some(m) => (m.family.clone(), m.variant.clone()),
            None => simple_name(p.provider, &p.model_id, None),
        })
        .collect();
    for (i, p) in participants.iter_mut().enumerate() {
        let (family, variant) = &info[i];
        let shared = info.iter().filter(|(f, _)| f == family).count() > 1;
        p.name = if shared && !variant.is_empty() { format!("{family} {variant}") } else { family.clone() };
    }
}

pub fn participant_for(model: &ModelInfo, color: usize) -> Participant {
    Participant {
        effort: Effort::default(),
        provider: model.provider,
        model_id: model.id.clone(),
        name: model.family.clone(),
        kind: model.kind,
        vision: model.vision,
        enabled: true,
        color,
    }
}

// ---------- Storage ----------

/// Everything lives in one folder: settings.json, chats/*.json, images/*.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn open() -> Self {
        let root = std::env::var_os("CONSORTIUM_DATA_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                directories::ProjectDirs::from("com", "bazsec", "Consortium")
                    .map(|d| d.data_dir().to_path_buf())
            })
            .unwrap_or_else(|| PathBuf::from(".consortium-data"));
        let _ = fs::create_dir_all(root.join("chats"));
        let _ = fs::create_dir_all(root.join("images"));
        Self { root }
    }

    pub fn images_dir(&self) -> PathBuf {
        self.root.join("images")
    }

    pub fn load_settings(&self) -> Settings {
        fs::read(self.root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) {
        let path = self.root.join("settings.json");
        if let Ok(json) = serde_json::to_vec_pretty(settings) {
            write_atomic(&path, &json);
            restrict_permissions(&path);
        }
    }

    pub fn load_chats(&self) -> Vec<Chat> {
        let mut chats: Vec<Chat> = fs::read_dir(self.root.join("chats"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| fs::read(e.path()).ok())
            .filter_map(|b| serde_json::from_slice(&b).ok())
            .collect();
        chats.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        chats
    }

    pub fn save_chat(&self, chat: &Chat) {
        let mut chat = chat.clone();
        // Never persist half-written replies.
        chat.messages.retain(|m| !m.pending);
        if let Ok(json) = serde_json::to_vec_pretty(&chat) {
            write_atomic(&self.root.join("chats").join(format!("{}.json", chat.id)), &json);
        }
    }

    pub fn delete_chat(&self, chat: &Chat) {
        let _ = fs::remove_file(self.root.join("chats").join(format!("{}.json", chat.id)));
        let images = self.images_dir();
        for path in chat.messages.iter().flat_map(|m| &m.images) {
            if path.starts_with(&images) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) {
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

/// Copies a user-picked image into the app's image folder, downscaled so it is
/// cheap to send to vision models. Returns the stored path.
pub fn import_image(images_dir: &Path, source: &Path) -> Result<PathBuf, String> {
    let img = image::open(source).map_err(|e| format!("Couldn't open image: {e}"))?;
    let img = if img.width().max(img.height()) > 1568 {
        img.resize(1568, 1568, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let path = images_dir.join(format!("{}.jpg", new_id()));
    img.to_rgb8()
        .save_with_format(&path, image::ImageFormat::Jpeg)
        .map_err(|e| format!("Couldn't save image: {e}"))?;
    Ok(path)
}

pub fn save_generated_image(images_dir: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    let ext = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => "jpg",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => "png",
    };
    let path = images_dir.join(format!("{}.{ext}", new_id()));
    fs::write(&path, bytes).map_err(|e| format!("Couldn't save image: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod name_tests {
    use super::*;

    fn n(p: Provider, id: &str) -> String {
        let (f, v) = simple_name(p, id, None);
        format!("{f} {v}").trim().to_string()
    }

    #[test]
    fn simple_names() {
        assert_eq!(n(Provider::Anthropic, "claude-opus-5-5"), "Claude Opus 5.5");
        assert_eq!(n(Provider::Anthropic, "claude-sonnet-4-6"), "Claude Sonnet 4.6");
        assert_eq!(n(Provider::OpenAI, "gpt-5.2"), "ChatGPT 5.2");
        assert_eq!(n(Provider::OpenAI, "gpt-5.2-mini"), "ChatGPT 5.2 Mini");
        assert_eq!(n(Provider::Gemini, "gemini-3-pro"), "Gemini 3 Pro");
        assert_eq!(n(Provider::Xai, "grok-4"), "Grok 4");
        assert_eq!(n(Provider::Together, "moonshotai/Kimi-K3.1-Pro"), "Kimi K3.1 Pro");
        assert_eq!(n(Provider::Together, "deepseek-ai/DeepSeek-V4.1-Flash"), "DeepSeek V4.1 Flash");
        assert_eq!(n(Provider::Together, "Qwen/Qwen4-Max"), "Qwen 4 Max");
        assert_eq!(n(Provider::Together, "Qwen/Qwen3.5-397B-A17B"), "Qwen 3.5");
        assert_eq!(n(Provider::Together, "google/flash-image-3.1"), "Nano Banana 3.1");
        assert_eq!(n(Provider::Together, "google/gemini-3-pro-image"), "Nano Banana 3 Pro");
        assert_eq!(n(Provider::Together, "openai/gpt-image-2"), "GPT Image 2");
    }

    /// Prints names and featured picks for a saved Together catalog:
    /// CATALOG=path cargo test print_catalog -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_catalog() {
        let path = std::env::var("CATALOG").unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let list = v.as_array().cloned().or_else(|| v["data"].as_array().cloned()).unwrap();
        for m in list {
            let t = m["type"].as_str().unwrap_or("");
            if t != "chat" && t != "image" { continue }
            let id = m["id"].as_str().unwrap();
            let (f, var) = simple_name(Provider::Together, id, m["display_name"].as_str());
            println!("{t:5} {:<26} {id}", format!("{f} {var}"));
        }
    }
}

#[cfg(test)]
mod durations {
    use super::short_duration;

    #[test]
    fn grok_takes_an_effort() {
        assert!(super::supports_effort(super::Provider::Xai, super::ModelKind::Chat, "grok-4.7"));
    }

    #[test]
    fn formats_tokens_and_cost() {
        assert_eq!(super::short_tokens(850), "850 tokens");
        assert_eq!(super::short_tokens(14_300), "14k tokens");
        assert_eq!(super::short_tokens(1_250_000), "1.2M tokens");
        assert_eq!(super::short_cost(super::cost_of([10_000, 2_000], 0.5, 1.5)), "$0.008");
        assert_eq!(super::short_cost(0.0002), "<$0.001");
    }

    #[test]
    fn formats_step_lengths() {
        assert_eq!(short_duration(400), "0s");
        assert_eq!(short_duration(8_200), "8s");
        assert_eq!(short_duration(130_000), "2m 10s");
        assert_eq!(short_duration(3_840_000), "1h 4m");
    }
}
