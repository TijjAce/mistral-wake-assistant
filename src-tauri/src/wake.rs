//! Feature `wake-word` : capture micro (cpal, 16 kHz mono) → détection locale
//! sherpa-onnx → événement Tauri `wake-word-detected` émis vers le frontend.
//!
//! Prérequis : `SHERPA_KWS_MODEL_DIR` (répertoire du modèle KWS sherpa-onnx) et,
//! sous Linux, `libasound2-dev` pour compiler cpal.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use tauri::{AppHandle, Emitter};

use crate::kws::WakeWordDetector;

pub fn start(app: AppHandle, keywords: String) -> Result<(), String> {
    let model_dir = std::env::var("SHERPA_KWS_MODEL_DIR")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| "variable d'environnement SHERPA_KWS_MODEL_DIR manquante".to_string())?;

    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "aucun périphérique d'entrée audio détecté".to_string())?;
    let config = cpal::StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(16000),
        buffer_size: cpal::BufferSize::Default,
    };

    std::thread::spawn(move || {
        let mut detector = match WakeWordDetector::new(&model_dir, &keywords) {
            Ok(d) => d,
            Err(e) => {
                let _ = app.emit("wake-word-error", e);
                return;
            }
        };
        let stream = device.build_input_stream(
            &config,
            move |data: &[i16], _: &cpal::InputCallbackInfo| {
                if let Some(keyword) = detector.feed(data) {
                    let _ = app.emit("wake-word-detected", keyword);
                }
            },
            |e| eprintln!("erreur du flux micro: {e}"),
            None,
        );
        match stream {
            Ok(s) => {
                if let Err(e) = s.play() {
                    eprintln!("démarrage du micro: {e}");
                }
                std::thread::park();
            }
            Err(e) => eprintln!("création du flux micro: {e}"),
        }
    });

    Ok(())
}
