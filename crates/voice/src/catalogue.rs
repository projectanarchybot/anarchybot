//! What is downloaded, from where and with what sum. Every file is of a fixed version, and
//! nothing that cannot be checked is here. The models are CC-BY-4.0 (Parakeet by NVIDIA, Pocket
//! TTS by Kyutai, the voice "eve" from the VCTK corpus); Pocket TTS is MIT.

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
