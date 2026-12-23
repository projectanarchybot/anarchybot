//! What is downloaded, from where and with what sum. Every file is of a fixed version, and
//! nothing that cannot be checked is here. The models are CC-BY-4.0 (Parakeet by NVIDIA, Pocket
//! TTS by Kyutai, the voice "eve" from the VCTK corpus); Nemotron (NVIDIA, the live hearing) is
//! OpenMDW-1.1; the detector of speech (Silero) is MIT, as Pocket TTS.

use anarchy_tools::Wanted;

#[derive(Debug, Clone, Copy)]
pub(crate) struct File {
    /// What it is called where it is kept. Never taken from what was downloaded.
    pub name: &'static str,
    pub address: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

impl File {
    pub(crate) fn wanted(self) -> Wanted<'static> {
        Wanted {
            address: self.address,
            bytes: Some(self.bytes),
            sha256: Some(self.sha256),
        }
    }
}

pub(crate) const HEARING: &[File] = &[
    File {
        name: "encoder.int8.onnx",
        address: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/encoder.int8.onnx",
        bytes: 653312901,
        sha256: "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8",
    },
    File {
        name: "decoder.int8.onnx",
        address: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/decoder.int8.onnx",
        bytes: 11845274,
        sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
    },
    File {
        name: "joiner.int8.onnx",
        address: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/joiner.int8.onnx",
        bytes: 6355277,
        sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
    },
    File {
        name: "tokens.txt",
        address: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/tokens.txt",
        bytes: 93939,
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    },
    File {
        name: "bpe.vocab",
        address: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/bpe.vocab",
        bytes: 117408,
        sha256: "41d5e71b3591642eff088151efd7acd4e750124cc0054c8ba9fa3245187a4804",
    },
];

pub(crate) const SPEAKING: &[File] = &[
    File {
        name: "model.safetensors",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/1e08e6a23401048648a9fdcfde2f89348215c2a7/languages/portuguese/model.safetensors",
        bytes: 219029196,
        sha256: "28e20f32515ba8bd0eaec69671f11f8921414fcdc375aa072fa09f46cc1057c5",
    },
    File {
        name: "tokenizer.json",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/4e1e0a3e611c51c0b4ed8174fc10f32a54644303/languages/portuguese/tokenizer.json",
        bytes: 247014,
        sha256: "b33e269f7f042a763080d71ba087d74d2f6759674b238a723c028e436b1a25ab",
    },
    File {
        name: "eve.safetensors",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/eve.safetensors",
        bytes: 6145848,
        sha256: "86840ca3163b6050212ff37e9048575581aff75b74fb40d74ae2f52e6366fc7a",
    },
    File {
        name: "portuguese.yaml",
        address: "https://raw.githubusercontent.com/kyutai-labs/pocket-tts/v4.0.1/pocket_tts/config/portuguese.yaml",
        bytes: 1552,
        sha256: "80e1ad86c2e6e1ae0ba979cebc0c9b9964f2e976c9774ebe4df9cabf85787399",
    },
];

/// What the hearing of a call needs besides: the model that hears as one speaks, and the detector.
pub(crate) const LIVE: &[File] = &[
    File {
        name: "live-encoder.int8.onnx",
        address: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/encoder.int8.onnx",
        bytes: 657601403,
        sha256: "012e9321373af99021415e0b0eb3ec827b4be3153be6f30d9b448fe65e896e68",
    },
    File {
        name: "live-decoder.int8.onnx",
        address: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/decoder.int8.onnx",
        bytes: 14978075,
        sha256: "19f9c98fc6d0a2c33a65a43b36fdb2e914c26c0aa9764be3aebc502a1e982fb0",
    },
    File {
        name: "live-joiner.int8.onnx",
        address: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/joiner.int8.onnx",
        bytes: 9504438,
        sha256: "4101c7c679a0bc30483794b27a059e34e79232aa2068d78d51231a22c8b0d7ce",
    },
    File {
        name: "live-tokens.txt",
        address: "https://huggingface.co/csukuangfj2/sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-560ms-int8-2026-06-11/resolve/ab43d895f5985b1bbab8b6eac8607fcdc05343f3/tokens.txt",
        bytes: 131440,
        sha256: "729cc103155bafa785f9cd45746cd41cabe97eab7182fc04d594129587958f8a",
    },
    File {
        name: "silero_vad.onnx",
        address: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx",
        bytes: 643854,
        sha256: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
    },
];

/// What speaking English needs, with the same voice. Downloaded only for who is spoken to in it.
pub(crate) const ENGLISH: &[File] = &[
    File {
        name: "en-model.safetensors",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/model.safetensors",
        bytes: 219029196,
        sha256: "4c56cbd171c63e8a26ea61f5d48b8a0cd8f3c51f4652c0ab9a19bfcced8c931d",
    },
    File {
        name: "en-tokenizer.json",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/00eac05ed3d16bdc3f6b5d598874019c34a89214/languages/english/tokenizer.json",
        bytes: 245020,
        sha256: "f498428e1eafee50492f7be13dc9bfafcfc12e508cd0eb1b01c92ecd5d8c6687",
    },
    File {
        name: "en-eve.safetensors",
        address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/eve.safetensors",
        bytes: 6145848,
        sha256: "4444e6c2671a068ce385bba95fa6dd079e6432e51979ad1bfccd48d618363412",
    },
    File {
        name: "english.yaml",
        address: "https://raw.githubusercontent.com/kyutai-labs/pocket-tts/v4.0.1/pocket_tts/config/english.yaml",
        bytes: 1652,
        sha256: "8d0995b68708db77558b1a385df1fca7fd2f3d240da7619f864a9d37a7154af6",
    },
];

/// The program that speaks, for this kind of machine.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const PROGRAM: Option<File> = Some(File {
    name: "pocket-tts.tar.gz",
    address: "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/pocket-tts-3.3.0-x86_64-unknown-linux-gnu.tar.gz",
    bytes: 8641335,
    sha256: "9abff0aa138a804e44052952d8c3bdaae247fb267ca8f4b83fe178897d1a0559",
});
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const PROGRAM: Option<File> = Some(File {
    name: "pocket-tts.tar.gz",
    address: "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/pocket-tts-3.3.0-aarch64-unknown-linux-gnu.tar.gz",
    bytes: 8172287,
    sha256: "2b9a727bffd86ea6d73370d675cbd91a7db118f11b7f5a60343c2d5da12b187a",
});
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(crate) const PROGRAM: Option<File> = Some(File {
    name: "pocket-tts.tar.gz",
    address: "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/pocket-tts-3.3.0-aarch64-apple-darwin.tar.gz",
    bytes: 7696220,
    sha256: "ee9ca6c7c000ee72c5846e3a8ba01d08f56636d94a614d2259c3f12b8fd69afa",
});
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub(crate) const PROGRAM: Option<File> = Some(File {
    name: "pocket-tts.zip",
    address: "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/pocket-tts-3.3.0-x86_64-pc-windows-msvc.zip",
    bytes: 7914990,
    sha256: "98753041f2e65744b989776f87bccb93f1f574a08afe1890c5427ec94cd6309c",
});
#[cfg(not(any(
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "aarch64"),
    all(target_os = "macos", target_arch = "aarch64")
)))]
pub(crate) const PROGRAM: Option<File> = None;
