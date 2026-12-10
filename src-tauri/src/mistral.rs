use serde::{Deserialize, Serialize};

pub const DEFAULT_MODEL: &str = "mistral-small-latest";
const CHAT_COMPLETIONS_URL: &str = "https://api.mistral.ai/v1/chat/completions";
const AGENTS_URL: &str = "https://api.mistral.ai/v1/agents";
const AGENT_COMPLETIONS_URL: &str = "https://api.mistral.ai/v1/agents/completions";

/// Garde-fou : la clé API ne transite que sur TLS (HTTPS), jamais en clair sur le réseau.
fn ensure_https(url: &str) -> Result<(), String> {
    if url.starts_with("https://") {
        Ok(())
    } else {
        Err("refus d'appeler l'API Mistral hors HTTPS".to_string())
    }
}

/// Clé fournie par l'UI (champ mot de passe) prioritaire sur la variable d'environnement.
/// La clé n'est jamais écrite sur disque ni journalisée.
pub fn resolve_api_key(provided: Option<&str>) -> Result<String, String> {
    if let Some(k) = provided.map(str::trim).filter(|k| !k.is_empty()) {
        return Ok(k.to_string());
    }
    std::env::var("MISTRAL_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| {
            "aucune clé API fournie (champ de l'app ou variable MISTRAL_API_KEY)".to_string()
        })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ChatMessage,
}

pub async fn chat(
    api_key: &str,
    messages: &[ChatMessage],
    model: &str,
    temperature: f32,
    max_tokens: Option<u32>,
    web_search: bool,
) -> Result<String, String> {
    if messages.is_empty() {
        return Err("la liste de messages ne doit pas être vide".to_string());
    }
    if web_search {
        return web_search_chat(api_key, messages, model).await;
    }
    ensure_https(CHAT_COMPLETIONS_URL)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| format!("création du client HTTP: {e}"))?;

    let body = ChatCompletionRequest {
        model,
        messages,
        temperature,
        max_tokens,
    };

    let response = client
        .post(CHAT_COMPLETIONS_URL)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("appel à l'API Mistral: {e}"))?;

    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("lecture de la réponse: {e}"))?;
    if !status.is_success() {
        return Err(format!("l'API Mistral a renvoyé {status}: {text}"));
    }

    let parsed: ChatCompletionResponse =
        serde_json::from_str(&text).map_err(|e| format!("JSON invalide reçu: {e}"))?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| "réponse reçue sans choix (choices vide)".to_string())
}

pub fn api_key_present() -> bool {
    std::env::var("MISTRAL_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .is_some()
}

// ---------------------------------------------------------------------------
// Agent web : outil web_search de Mistral (utilisé pour prix, actus, etc.)
// ---------------------------------------------------------------------------

static WEB_AGENT_ID: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Extrait le texte d'un contenu de message (chaîne ou liste de blocs de contenu).
fn extract_text(content: &serde_json::Value) -> String {
    match content {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| {
                if b["type"] == "text" {
                    b["text"].as_str().map(str::to_string)
                } else if b["type"] == "tool_reference" {
                    b["title"]
                        .as_str()
                        .or(b["url"].as_str())
                        .map(|s| format!("[source : {s}]"))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    }
}

async fn web_agent_id(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
) -> Result<String, String> {
    if let Some(id) = WEB_AGENT_ID.lock().unwrap().clone() {
        return Ok(id);
    }
    ensure_https(AGENTS_URL)?;
    let body = serde_json::json!({
        "model": model,
        "name": "wake-assistant-web",
        "instructions": "Tu es un assistant vocal concis. Quand l'utilisateur demande des prix, des disponibilités, des actualités ou des faits récents, utilise OBLIGATOIREMENT l'outil web_search, puis réponds en français en citant les sources (URL). Pour le reste, réponds directement sans outil.",
        "tools": [{ "type": "web_search" }]
    });
    let response = client
        .post(AGENTS_URL)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("création de l'agent web: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("lecture de la réponse: {e}"))?;
    if !status.is_success() {
        return Err(format!("création de l'agent web: {status}: {text}"));
    }
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("JSON invalide reçu: {e}"))?;
    let id = v["id"]
        .as_str()
        .ok_or_else(|| "l'agent créé n'a pas d'id".to_string())?
        .to_string();
    *WEB_AGENT_ID.lock().unwrap() = Some(id.clone());
    Ok(id)
}

/// Chat via l'agent Mistral équipé de l'outil web_search (HTTPS uniquement).
async fn web_search_chat(
    api_key: &str,
    messages: &[ChatMessage],
    model: &str,
) -> Result<String, String> {
    ensure_https(AGENT_COMPLETIONS_URL)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| format!("création du client HTTP: {e}"))?;
    let agent_id = web_agent_id(&client, api_key, model).await?;
    let body = serde_json::json!({ "agent_id": agent_id, "messages": messages });
    let response = client
        .post(AGENT_COMPLETIONS_URL)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("appel à l'agent web: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("lecture de la réponse: {e}"))?;
    if !status.is_success() {
        return Err(format!("l'agent web a répondu {status}: {text}"));
    }
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("JSON invalide reçu: {e}"))?;
    let answer = extract_text(&v["choices"][0]["message"]["content"]);
    if answer.trim().is_empty() {
        return Err("l'agent web n'a renvoyé aucun texte".to_string());
    }
    Ok(answer)
}
