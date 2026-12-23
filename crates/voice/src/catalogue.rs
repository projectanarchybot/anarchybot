//! What is downloaded, from where and with what sum. Every file is of a fixed version, and
//! nothing that cannot be checked is here. The models are CC-BY-4.0 (Parakeet by NVIDIA, Pocket
//! TTS by Kyutai, the voices "eve", "mary", "vera" and "charles" from the VCTK corpus, "alba" by
//! Alba Mackenna); Nemotron (NVIDIA, the live hearing) is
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

/// A voice and its file of each language, Portuguese and then English.
pub(crate) struct Voice {
    pub name: &'static str,
    pub languages: [Spoken; 2],
}

/// The voice of one language: what the speech program is asked for, and the file behind it.
pub(crate) struct Spoken {
    pub url: &'static str,
    pub file: File,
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
/// The voices a bot can speak with besides `eve`, which comes with the voice. Each is
/// downloaded when first used, into the place the speech program looks for what an address of
/// `voice.invalid` names: its sum is the SHA-256 of that address, and the address leads nowhere.
pub(crate) const VOICES: &[Voice] = &[
    Voice {
        name: "mary",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/mary.safetensors",
                file: File {
                    name: ".cache/pocket_tts/b835153545ef4f24da48e912c48726e4dbfaa71e82bbf963b418c557c0b1222d.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/mary.safetensors",
                    bytes: 5949240,
                    sha256: "148e07e6297293af34ea09bcbe2039eb703060c6650122f7de1dd116d4a94226",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/mary.safetensors",
                file: File {
                    name: ".cache/pocket_tts/dcb59dcb0b9e029d140401d0d46c5cf6c1cbeac2ba336f963a54e35193804f4f.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/mary.safetensors",
                    bytes: 5949240,
                    sha256: "fc75f7c7cefa8c0b1957ac564037dfaac053dd067ceeffff27982f87314b5a35",
                },
            },
        ],
    },
    Voice {
        name: "vera",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/vera.safetensors",
                file: File {
                    name: ".cache/pocket_tts/41f599f53736c95d7fb0881bc2061da1da7eead2c1523bc8aa208b3ec75d6cf8.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/vera.safetensors",
                    bytes: 6686520,
                    sha256: "8f802122e2970eb3ae7f193ba3b6604f8da3cc4d59f932e5b30a6fae995dfdeb",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/vera.safetensors",
                file: File {
                    name: ".cache/pocket_tts/bcfd4c94b073f32b2cbb06e90a36f0807dbc3a1fd09f752a763a423aa10e29fe.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/vera.safetensors",
                    bytes: 6686520,
                    sha256: "fe136ebb9c88b65803e73ab8fc04fcc7faaa5aa790559bdab3d2382826eea44a",
                },
            },
        ],
    },
    Voice {
        name: "charles",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/charles.safetensors",
                file: File {
                    name: ".cache/pocket_tts/860d1b2ebf7761aff521fb9be4e82a45a91b22a17579950de20bcd5026693047.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/charles.safetensors",
                    bytes: 6195000,
                    sha256: "26654297467c0a3541a37c8e64be9cbad7a78d86bc8f8b51e58874e7eecfd800",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/charles.safetensors",
                file: File {
                    name: ".cache/pocket_tts/1c31123eb0971dadc9e142da955e7c8f5d92661133e76c6c6a3e65a2a989a2e4.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/charles.safetensors",
                    bytes: 6195000,
                    sha256: "007c66f069aa3a564139974e5d4e1e1902ae95d91e76963bee64f4309a75cf8f",
                },
            },
        ],
    },
    Voice {
        name: "alba",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/alba.safetensors",
                file: File {
                    name: ".cache/pocket_tts/2f73404488e8f6230c7e81e01bc033420f596e8830def62cba31fc9159fc9546.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/alba.safetensors",
                    bytes: 6244152,
                    sha256: "494d52b7f3b91ed4ff3dec90b44a7f985194485cf5c46cf903867ae8fdc6d2aa",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/alba.safetensors",
                file: File {
                    name: ".cache/pocket_tts/0f3f605b8dc8939e3f6b47a33116f1869cf4a8c7d04693276dc6c18b22840625.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/alba.safetensors",
                    bytes: 6244152,
                    sha256: "5850f417028fb2bf6de31e5e395e56ee7a21ac0e52ef31aebd4a6a2847d72e9c",
                },
            },
        ],
    },
    Voice {
        name: "caro_davy",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/caro_davy.safetensors",
                file: File {
                    name: ".cache/pocket_tts/6a8da15adb4b6298f14eb08bd8714a6b89b067007e4ef8cfd2fc3c8df3bbb8e7.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/caro_davy.safetensors",
                    bytes: 5064504,
                    sha256: "1c6ad7eb3746121912edda71d26e411f4a3150c0080c07147bccf07e84765df2",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/caro_davy.safetensors",
                file: File {
                    name: ".cache/pocket_tts/0bd0c8b96bd53977c8b90694cd96d40fdb08c69fc87d4d921faece1dedf2b858.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/caro_davy.safetensors",
                    bytes: 5064504,
                    sha256: "90309a130521328aa79f33b5ccc6008ba26163f621967455c0ed5c7b9e2854fd",
                },
            },
        ],
    },
    Voice {
        name: "peter_yearsley",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/peter_yearsley.safetensors",
                file: File {
                    name: ".cache/pocket_tts/13a8b99805652d8403a5fb374dc130453bc65e674375cf97fca18c3b189bc8f6.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/peter_yearsley.safetensors",
                    bytes: 3639088,
                    sha256: "dbbaf9f0f8f352ca95d7817d49343c5af7d1fc76855e9be8ab7bda398d78fcaf",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/peter_yearsley.safetensors",
                file: File {
                    name: ".cache/pocket_tts/5ca697b8054e8a6cdd4dd6b586b75d79add80344b2c8243e75bb497a1322cdca.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/peter_yearsley.safetensors",
                    bytes: 3639088,
                    sha256: "f0eb3f23bb8e2ce5203a27ee4369ebeba07eda564cecebd84ccbdb4d9507cbca",
                },
            },
        ],
    },
    Voice {
        name: "bill_boerst",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/bill_boerst.safetensors",
                file: File {
                    name: ".cache/pocket_tts/a7cdcc8eeb32466bbca24fdecc407c986db5fc671fecfc50b444930ad291660d.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/bill_boerst.safetensors",
                    bytes: 6539064,
                    sha256: "955d3ddd5455ecde43fbf92bbb48d90a6c50ddce4cacd369cb20dab002abaa0c",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/bill_boerst.safetensors",
                file: File {
                    name: ".cache/pocket_tts/41c9b868c47fe77a6c32ef79ba20afe1a71a05fa16718e017174b6cbfef111cc.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/bill_boerst.safetensors",
                    bytes: 6539064,
                    sha256: "a4510681c5ca6ac978b9fee83fc8a0d6569f7627b380caab0c5d23c53e4c0607",
                },
            },
        ],
    },
    Voice {
        name: "marius",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/marius.safetensors",
                file: File {
                    name: ".cache/pocket_tts/a9413e81ebc6ef522897ec5c4ebe9aa1b89114a84f148182a98b5ef48f1fe071.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/marius.safetensors",
                    bytes: 6244152,
                    sha256: "9f6cc305d08f6652aa15ff0ac17c216bcd17a3fe50432afc0bcab6cd4573cbdd",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/marius.safetensors",
                file: File {
                    name: ".cache/pocket_tts/5dae12d0b44822fdd1ae2e2d03f944a5516496dcb84d6b67565af9e0b6e18deb.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/marius.safetensors",
                    bytes: 6244152,
                    sha256: "05621a1fa88bfe110063dd6fd206d0262891e374a36a04edc309317e961f14c9",
                },
            },
        ],
    },
    Voice {
        name: "javert",
        languages: [
            Spoken {
                url: "http://voice.invalid/pt/javert.safetensors",
                file: File {
                    name: ".cache/pocket_tts/008f65b6e8d1cabf4ce17cc4a7191de7995fb46157e72a62928883275c41071a.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/portuguese/embeddings/javert.safetensors",
                    bytes: 6145848,
                    sha256: "1c8cb25be8928811ab7632a0a915f88ef52d05447352ac5d9fee679b62715224",
                },
            },
            Spoken {
                url: "http://voice.invalid/en/javert.safetensors",
                file: File {
                    name: ".cache/pocket_tts/e11186e7bad1480e8f1f8f32e138a1d5dde99223865d0519ac06dd08a314739b.safetensors",
                    address: "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a7056f505a4a8ca72d8b5fb1440071d6f1a35739/languages/english/embeddings/javert.safetensors",
                    bytes: 6145848,
                    sha256: "2bfe465c053195e9650cbdee889de3c941971ced3f2c69f71ad3e91cde202948",
                },
            },
        ],
    },
];
