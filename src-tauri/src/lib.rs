mod mistral;
#[cfg(feature = "wake-word")]
mod kws;
#[cfg(feature = "wake-word")]
mod wake;

use mistral::ChatMessage;

#[tauri::command]
async fn mistral_chat(
    messages: Vec<ChatMessage>,
    model: Option<String>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    api_key: Option<String>,
    web_search: Option<bool>,
) -> Result<String, String> {
    let api_key = mistral::resolve_api_key(api_key.as_deref())?;
    let model = model
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| mistral::DEFAULT_MODEL.to_string());
    mistral::chat(
        &api_key,
        &messages,
        &model,
        temperature.unwrap_or(0.7),
        max_tokens,
        web_search.unwrap_or(false),
    )
    .await
}

#[tauri::command]
fn api_key_status() -> bool {
    mistral::api_key_present()
}

#[cfg(feature = "wake-word")]
#[tauri::command]
fn start_wake_word_listener(app: tauri::AppHandle, keywords: String) -> Result<(), String> {
    wake::start(app, keywords)
}

pub fn run() {
    let builder = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![mistral_chat, api_key_status]);

    #[cfg(feature = "wake-word")]
    let builder = builder.invoke_handler(tauri::generate_handler![start_wake_word_listener]);

    builder
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application Tauri");
}
