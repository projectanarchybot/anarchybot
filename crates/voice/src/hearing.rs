//! Parakeet, through sherpa-onnx, which keeps everything unsafe inside itself.

use std::{fs::File, io::BufReader, path::Path};

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};

use crate::{
    protocol::Failure,
    wav::{Wav, join},
};

/// Beyond these, more names only make the hearing of everything else worse.
const MOST_NAMES: usize = 40;
const NAME_WEIGHT: f32 = 1.5;

pub(crate) struct Ears(OfflineRecognizer);

impl std::fmt::Debug for Ears {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Ears")
    }
}

impl Ears {
    pub(crate) fn load(folder: &Path) -> Result<Self, Failure> {
        let at = |name: &str| Some(folder.join(name).to_string_lossy().into_owned());
        let mut config = OfflineRecognizerConfig::default();
        let model = &mut config.model_config;
        model.transducer.encoder = at("encoder.int8.onnx");
        model.transducer.decoder = at("decoder.int8.onnx");
        model.transducer.joiner = at("joiner.int8.onnx");
        model.tokens = at("tokens.txt");
        model.bpe_vocab = at("bpe.vocab");
        model.modeling_unit = Some("bpe".to_owned());
        model.model_type = Some("nemo_transducer".to_owned());
        model.num_threads = crate::model_threads();
        // The one that takes the names to listen for.
        config.decoding_method = Some("modified_beam_search".to_owned());
        config.hotwords_score = NAME_WEIGHT;
        OfflineRecognizer::create(&config)
            .map(Self)
            .ok_or(Failure::Broken)
    }

    pub(crate) fn hear(
        &self,
        file: &Path,
        names: &[String],
        from: Option<u32>,
    ) -> Result<String, Failure> {
        let file = File::open(file).map_err(|_| Failure::Broken)?;
        let mut wav = Wav::open(BufReader::new(file)).map_err(|_| Failure::Broken)?;
        if from.is_some() {
            wav = wav.by_lines();
        }
        let names = names
            .iter()
            .take(MOST_NAMES)
            .map(|name| name.replace(['/', '\n'], " "))
            .collect::<Vec<_>>()
            .join("/");
        let mut heard = String::new();
        loop {
            let at = wav.at();
            let Some(samples) = wav.window().map_err(|_| Failure::Broken)? else {
                break;
            };
            let stream = if names.is_empty() {
                self.0.create_stream()
            } else {
                self.0.create_stream_with_hotwords(&names)
            };
            stream.accept_waveform(16_000, &samples);
            self.0.decode(&stream);
            let said = stream.get_result().ok_or(Failure::Broken)?.text;
            join(&mut heard, said.trim(), from.map(|from| from + at));
        }
        Ok(heard)
    }
}
