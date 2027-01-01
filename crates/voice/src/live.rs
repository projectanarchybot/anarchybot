//! Hearing as one speaks: Nemotron streaming, through sherpa-onnx. The detector of speech says
//! when the person speaks and when they ended, and only then is the model run, so that silence
//! costs next to nothing.

use std::{collections::VecDeque, path::Path};

use sherpa_onnx::{
    OnlineRecognizer, OnlineRecognizerConfig, OnlineStream, SileroVadModelConfig, VadModelConfig,
    VoiceActivityDetector,
};
use tokio::sync::mpsc::{Receiver, Sender};

use crate::protocol::{Failure, HEARD_RATE, Heard, Language, Pause};

const RATE: i32 = HEARD_RATE as i32;
/// The window the detector works on.
const WINDOW: i32 = 512;
/// Speech of this long stops the bot: a cough or a knock is shorter.
const INTERRUPTS_AFTER: usize = HEARD_RATE as usize * 3 / 10;
/// Kept from before the detector says speech, so that no beginning is lost.
const BEFORE: usize = HEARD_RATE as usize / 2;
/// Silence given to the model at the end. It works by pieces of 0.56 s, and the silence that ended
/// the speech has already filled the last one: this is only for what falls right on the edge.
const TAIL: usize = HEARD_RATE as usize * 8 / 100;

pub(crate) struct Live {
    model: OnlineRecognizer,
    detector: String,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Live")
    }
}

impl Live {
    pub(crate) fn load(folder: &Path) -> Result<Self, Failure> {
        let at = |name: &str| Some(folder.join(name).to_string_lossy().into_owned());
        let mut config = OnlineRecognizerConfig::default();
        let model = &mut config.model_config;
        model.transducer.encoder = at("live-encoder.int8.onnx");
        model.transducer.decoder = at("live-decoder.int8.onnx");
        model.transducer.joiner = at("live-joiner.int8.onnx");
        model.tokens = at("live-tokens.txt");
        model.num_threads = crate::model_threads();
        let model = OnlineRecognizer::create(&config).ok_or(Failure::Broken)?;
        Ok(Self {
            model,
            detector: folder
                .join("silero_vad.onnx")
                .to_string_lossy()
                .into_owned(),
        })
    }

    /// Takes the sound until it ends. Blocks, so it runs where blocking is fine.
    pub(crate) fn listen(
        &self,
        language: Language,
        pause: Pause,
        mut sound: Receiver<Vec<u8>>,
        heard: &Sender<Heard>,
    ) -> Result<(), Failure> {
        let detector = self.detector(pause)?;
        let mut before = VecDeque::with_capacity(BEFORE);
        let mut said: Option<(OnlineStream, String)> = None;
        let (mut speech, mut interrupted) = (0, false);
        while let Some(frame) = sound.blocking_recv() {
            // An empty frame ends what is said here and now, however loud the place goes on.
            if frame.is_empty() {
                let text = said.take().map(|(stream, _)| self.end(&stream));
                detector.reset();
                detector.clear();
                before.clear();
                (speech, interrupted) = (0, false);
                if heard
                    .blocking_send(Heard::Released(text.unwrap_or_default()))
                    .is_err()
                {
                    break;
                }
                continue;
            }
            let samples: Vec<f32> = frame
                .as_chunks::<2>()
                .0
                .iter()
                .map(|two| f32::from(i16::from_le_bytes(*two)) / 32_768.0)
                .collect();
            detector.accept_waveform(&samples);
            let speaking = detector.detected();
            speech = if speaking { speech + samples.len() } else { 0 };
            if speech >= INTERRUPTS_AFTER && !interrupted {
                interrupted = true;
                if heard.blocking_send(Heard::Speech).is_err() {
                    break;
                }
            }
            if let Some((stream, told)) = &mut said {
                let text = self.take(stream, &samples);
                if !text.is_empty() && text != *told {
                    told.clone_from(&text);
                    if heard.blocking_send(Heard::Partial(text)).is_err() {
                        break;
                    }
                }
            } else if speaking {
                let stream = self.stream(language);
                let before: Vec<f32> = before.drain(..).chain(samples).collect();
                self.take(&stream, &before);
                said = Some((stream, String::new()));
            } else {
                let spare = (before.len() + samples.len()).saturating_sub(BEFORE);
                before.drain(..spare.min(before.len()));
                before.extend(samples);
            }
            // The detector gives out a stretch of speech once it is followed by silence.
            if !detector.is_empty() {
                detector.clear();
                if let Some((stream, _)) = said.take() {
                    let text = self.end(&stream);
                    interrupted = false;
                    if !text.is_empty() && heard.blocking_send(Heard::Said(text)).is_err() {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn detector(&self, pause: Pause) -> Result<VoiceActivityDetector, Failure> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(self.detector.clone()),
                threshold: 0.5,
                min_silence_duration: f32::from(pause.millis()) / 1_000.0,
                min_speech_duration: 0.1,
                window_size: WINDOW,
                max_speech_duration: 60.0,
            },
            sample_rate: RATE,
            num_threads: 1,
            ..VadModelConfig::default()
        };
        VoiceActivityDetector::create(&config, 90.0).ok_or(Failure::Broken)
    }

    fn stream(&self, language: Language) -> OnlineStream {
        let stream = self.model.create_stream();
        let language = match language {
            Language::Pt => "pt",
            Language::En => "en",
            Language::Es => "es",
        };
        stream.set_option("language", language);
        stream
    }

    /// What the model understood of all that was said.
    fn end(&self, stream: &OnlineStream) -> String {
        self.take(stream, &[0.0; TAIL]);
        stream.input_finished();
        self.take(stream, &[])
    }

    /// Feeds the model, and returns what it understood so far.
    fn take(&self, stream: &OnlineStream, samples: &[f32]) -> String {
        if !samples.is_empty() {
            stream.accept_waveform(RATE, samples);
        }
        while self.model.is_ready(stream) {
            self.model.decode(stream);
        }
        let result = self.model.get_result(stream);
        result.map_or_else(String::new, |result| result.text.trim().to_owned())
    }
}
