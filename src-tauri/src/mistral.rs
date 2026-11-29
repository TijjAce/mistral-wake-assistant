use serde::{Deserialize, Serialize};

pub const DEFAULT_MODEL: &str = "mistral-small-latest";
const CHAT_COMPLETIONS_URL: &str = "https://api.mistral.ai/v1/chat/completions";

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
) -> Result<String, String> {
    if messages.is_empty() {
        return Err("la liste de messages ne doit pas être vide".to_string());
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
