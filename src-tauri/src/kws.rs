//! Détection de wake word 100 % locale via sherpa-onnx (`KeywordSpotter`).
//!
//! Nécessite un modèle KWS sherpa-onnx (fichiers `encoder.onnx`, `decoder.onnx`,
//! `joiner.onnx`, `tokens.txt`) pointé par `SHERPA_KWS_MODEL_DIR`.

pub struct WakeWordDetector {
    spotter: sherpa_onnx::KeywordSpotter,
    stream: sherpa_onnx::OnlineStream,
}

impl WakeWordDetector {
    pub fn new(model_dir: &str, keywords: &str) -> Result<Self, String> {
        let mut model_config = sherpa_onnx::OnlineModelConfig::default();
        model_config.transducer.encoder = Some(format!("{model_dir}/encoder.onnx"));
        model_config.transducer.decoder = Some(format!("{model_dir}/decoder.onnx"));
        model_config.transducer.joiner = Some(format!("{model_dir}/joiner.onnx"));
        model_config.tokens = Some(format!("{model_dir}/tokens.txt"));
        model_config.num_threads = 2;
        model_config.debug = false;

        let config = sherpa_onnx::KeywordSpotterConfig {
            model_config,
            ..Default::default()
        };
        let spotter = sherpa_onnx::KeywordSpotter::create(&config)
            .ok_or_else(|| format!("impossible de charger le modèle KWS dans {model_dir}"))?;
        let stream = spotter.create_stream_with_keywords(keywords);
        Ok(Self { spotter, stream })
    }

    /// Consomme un chunk PCM 16 kHz mono signé 16 bits ; retourne le wake word
    /// détecté, le cas échéant.
    pub fn feed(&mut self, pcm: &[i16]) -> Option<String> {
        let samples: Vec<f32> = pcm.iter().map(|&s| f32::from(s) / 32768.0).collect();
        self.stream.accept_waveform(16000, &samples);
        if !self.spotter.is_ready(&self.stream) {
            return None;
        }
        self.spotter.decode(&self.stream);
        if let Some(result) = self.spotter.get_result(&self.stream) {
            if !result.keyword.is_empty() {
                self.spotter.reset(&self.stream);
                return Some(result.keyword);
            }
        }
        None
    }
}
