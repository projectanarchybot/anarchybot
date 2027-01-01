//! The tools we know: what each one is, where its makers publish it and how it is started in the
//! protocol. Only what was read on their own pages, whose addresses are beside each.

/// Where the makers say which version is the latest.
#[derive(Debug, Clone, Copy)]
pub(super) enum Source {
    /// The releases of a repository on GitHub, which give the size and the sum of each file.
    GitHub(&'static str),
    /// The files of Kimi, with a list of sums for each version.
    Kimi,
}

/// The file of one system and processor.
#[derive(Debug, Clone, Copy)]
pub(super) struct Build {
    /// As in [`std::env::consts`].
    pub os: &'static str,
    pub arch: &'static str,
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

#[derive(Debug)]
pub(super) struct Listed {
    pub id: &'static str,
    pub name: &'static str,
    pub licence: &'static str,
    pub source: Source,
    /// The version installed where none newer was looked for.
    pub version: &'static str,
    /// What runs, inside what was unpacked, on Unix and on Windows. None: the Node of the person.
    pub program: Option<[&'static str; 2]>,
    /// A script inside what was unpacked, which the program runs.
    pub script: Option<&'static str>,
    /// The words that start it in the protocol.
    pub args: &'static [&'static str],
    /// How it behaves. `{folder}` is where it keeps its things.
    pub env: &'static [(&'static str, &'static str)],
    /// The words that sign it in on a page of its maker, with no terminal. Empty: it only asks in a
    /// terminal or takes a key from outside, and is not offered.
    pub sign_in: &'static [&'static str],
    pub builds: &'static [Build],
}

impl Listed {
    /// The file for where the server runs, when the makers publish one.
    pub(super) fn build(&self) -> Option<&'static Build> {
        self.builds.iter().find(|build| {
            (build.os.is_empty() || build.os == std::env::consts::OS)
                && (build.arch.is_empty() || build.arch == std::env::consts::ARCH)
        })
    }
}

impl Source {
    pub(super) fn address(self, version: &str, file: &str) -> String {
        match self {
            Self::GitHub(repository) => {
                format!("https://github.com/{repository}/releases/download/v{version}/{file}")
            }
            Self::Kimi => format!("{KIMI}/binaries/{version}/{file}"),
        }
    }

    /// Where it comes from, as the person is told.
    pub(super) fn host(self) -> &'static str {
        match self {
            Self::GitHub(_) => "github.com",
            Self::Kimi => "code.kimi.com",
        }
    }
}

/// <https://moonshotai.github.io/kimi-code/en/guides/getting-started>
pub(super) const KIMI: &str = "https://code.kimi.com/kimi-code";

pub(super) fn find(id: &str) -> Option<&'static Listed> {
    LIST.iter().find(|listed| listed.id == id)
}

const fn build(
    os: &'static str,
    arch: &'static str,
    file: &'static str,
    bytes: u64,
    sha256: &'static str,
) -> Build {
    Build {
        os,
        arch,
        file,
        bytes,
        sha256,
    }
}

pub(super) const LIST: &[Listed] = &[
    // <https://github.com/aaif-goose/goose>: `goose acp` (documentation/docs/guides/zed.md), the
    // variables in documentation/docs/guides/environment-variables.md.
    Listed {
        id: "goose",
        name: "Goose",
        licence: "Apache 2.0",
        source: Source::GitHub("aaif-goose/goose"),
        version: "1.64.0",
        program: Some(["goose", "goose-package/goose.exe"]),
        script: None,
        args: &["acp"],
        env: &[
            // By default it acts without asking.
            ("GOOSE_MODE", "approve"),
            ("GOOSE_DISABLE_KEYRING", "1"),
            ("GOOSE_PATH_ROOT", "{folder}"),
        ],
        sign_in: &[],
        builds: &[
            build(
                "linux",
                "x86_64",
                "goose-x86_64-unknown-linux-gnu.tar.gz",
                63_649_249,
                "a0a1f491f9adf74ed78ba81c0b75465aac3d7ff41dade4ff38c818336ad36b00",
            ),
            build(
                "linux",
                "aarch64",
                "goose-aarch64-unknown-linux-gnu.tar.gz",
                64_637_701,
                "a07eded07570c758fa02942dadbdb86a2496c9361fad800a51eeae352fe657e3",
            ),
            build(
                "windows",
                "x86_64",
                "goose-x86_64-pc-windows-msvc.zip",
                54_034_204,
                "a02da1200886369806c601bc0772acfdd8da6814d20b936a6ff3928b6537ba60",
            ),
            build(
                "macos",
                "x86_64",
                "goose-x86_64-apple-darwin.tar.gz",
                60_146_384,
                "431ab2fd814a02ea1d238618689edf884691c5e781766d627e5695f0f7bb8312",
            ),
            build(
                "macos",
                "aarch64",
                "goose-aarch64-apple-darwin.tar.gz",
                57_879_310,
                "ac65eeffd92a30e0efe35bcf49455ca62335d3e3b4c0e599ed985c4ee1889568",
            ),
        ],
    },
    // <https://opencode.ai/docs/cli/acp/>, its rules of what to ask in
    // <https://opencode.ai/docs/permissions.md>.
    Listed {
        id: "opencode",
        name: "OpenCode",
        licence: "MIT",
        source: Source::GitHub("anomalyco/opencode"),
        version: "2.6.7",
        program: Some(["opencode", "opencode.exe"]),
        script: None,
        args: &["acp"],
        env: &[
            // By default it allows everything.
            (
                "OPENCODE_CONFIG_CONTENT",
                r#"{"permissions":[{"action":"*","resource":"*","effect":"ask"}]}"#,
            ),
            ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
        ],
        sign_in: &[],
        builds: &[
            build(
                "linux",
                "x86_64",
                "opencode-linux-x64.tar.gz",
                129_773_307,
                "528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217",
            ),
            build(
                "linux",
                "aarch64",
                "opencode-linux-arm64.tar.gz",
                127_608_651,
                "0dfa90d9c80b232d017b6d14432306e47ed491eb9e99efdf2a8c2b4e261ee184",
            ),
            build(
                "windows",
                "x86_64",
                "opencode-windows-x64.zip",
                131_273_528,
                "f0714eb89b2dc8390b75f1a739f7ac6bd1a873b046db6673672dd9d8d939f1c2",
            ),
            build(
                "windows",
                "aarch64",
                "opencode-windows-arm64.zip",
                123_944_932,
                "bef0125416678332c391f9ef3f806b4b83961350572017f8639c6ded2660c385",
            ),
            build(
                "macos",
                "x86_64",
                "opencode-darwin-x64.zip",
                114_055_924,
                "b13e35a091aa5660a878ec47f572665c954259de610bdcbbe8377f2a6ee9350c",
            ),
            build(
                "macos",
                "aarch64",
                "opencode-darwin-arm64.zip",
                113_797_936,
                "d9e33dc8611784f98bfdf290a43fa3cd08c6c3da81e241bea583fe09c728ce51",
            ),
        ],
    },
    // <https://geminicli.com/docs/cli/acp-mode/>: one bundle for every system, which needs the
    // Node of the person.
    Listed {
        id: "gemini",
        name: "Gemini CLI",
        licence: "Apache 2.0",
        source: Source::GitHub("google-gemini/gemini-cli"),
        version: "0.74.1",
        program: None,
        script: Some("gemini.js"),
        args: &["--acp"],
        env: &[],
        sign_in: &[],
        builds: &[build(
            "",
            "",
            "gemini-cli-bundle.zip",
            25_487_274,
            "7d3c358a993cb526c96e18d50cbea5428f192f927dd349d5af9fde592ff3771b",
        )],
    },
    // <https://github.com/QwenLM/qwen-code>: `qwen --acp` (docs/users/integration-zed.md). Its
    // own package brings its Node.
    Listed {
        id: "qwen",
        name: "Qwen Code",
        licence: "Apache 2.0",
        source: Source::GitHub("QwenLM/qwen-code"),
        version: "0.31.0",
        program: Some(["qwen-code/node/bin/node", "qwen-code/node/node.exe"]),
        script: Some("qwen-code/lib/cli.js"),
        args: &["--acp"],
        env: &[],
        sign_in: &[],
        builds: &[
            build(
                "linux",
                "x86_64",
                "qwen-code-linux-x64.tar.gz",
                108_288_248,
                "c82febff23fb69d9bff76fdd6cb49ea18e41aea83c81349c8af01e1d018f3769",
            ),
            build(
                "linux",
                "aarch64",
                "qwen-code-linux-arm64.tar.gz",
                107_629_987,
                "aa9c6af14213f03ea2ac98777a78a813c8f6a49a157bd46e7b944b883ca6aeba",
            ),
            build(
                "windows",
                "x86_64",
                "qwen-code-win-x64.zip",
                89_439_322,
                "45ecd1a5781fedff4598706b9622da060c1585f4c968c2678154535020cf414d",
            ),
            build(
                "macos",
                "x86_64",
                "qwen-code-darwin-x64.tar.gz",
                102_121_692,
                "f4346f14a877d04e85de82c29d7d7913328fa3292910c8f5fb4c7c4b75971425",
            ),
            build(
                "macos",
                "aarch64",
                "qwen-code-darwin-arm64.tar.gz",
                100_539_489,
                "ab69b9fbfb975ae87ada6621a784ea00b3731234e67f96e8cca8fd7887269336",
            ),
        ],
    },
    // <https://moonshotai.github.io/kimi-code/en/reference/kimi-acp>, the variables in
    // <https://moonshotai.github.io/kimi-code/en/configuration/env-vars>. One file of its own,
    // with the sum in the manifest of each version.
    Listed {
        id: "kimi",
        name: "Kimi Code",
        licence: "MIT",
        source: Source::Kimi,
        version: "2.10.2",
        program: Some(["kimi", "kimi.exe"]),
        script: None,
        args: &["acp"],
        env: &[
            ("KIMI_CODE_HOME", "{folder}"),
            ("KIMI_CODE_NO_AUTO_UPDATE", "1"),
        ],
        sign_in: &["login"],
        builds: &[
            build(
                "linux",
                "x86_64",
                "kimi-code-linux-x64",
                196_218_048,
                "2eff4b558cf7dea968f4e86ccb16101bd109d97b93943f90173ff8d2ea2312c4",
            ),
            build(
                "linux",
                "aarch64",
                "kimi-code-linux-arm64",
                194_055_296,
                "dc044a9b587ed7c6cb472de07ac1f4689e46e4111de9fd7e0e8535c353571701",
            ),
            build(
                "windows",
                "x86_64",
                "kimi-code-win32-x64.exe",
                165_095_712,
                "7eb464dc28dfa178044afcbb15574d11869513b8708974d62487c7c29cbad828",
            ),
            build(
                "windows",
                "aarch64",
                "kimi-code-win32-arm64.exe",
                153_604_384,
                "6a13bbddec0a87ec9e71072af04166970e9d65a92d384ea3f17a9273af6113f9",
            ),
            build(
                "macos",
                "x86_64",
                "kimi-code-darwin-x64",
                196_074_800,
                "be052422dca746bc7547906d00a5b7cd914a3f771c29b3c274f37e092459c9b1",
            ),
            build(
                "macos",
                "aarch64",
                "kimi-code-darwin-arm64",
                193_737_264,
                "a4943f39c3502e64d07c891dfe975d1123755b7c3ca8919d62ed84744b2fe177",
            ),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_has_a_size_and_a_sum() {
        for listed in LIST {
            for build in listed.builds {
                assert_eq!(build.sha256.len(), 64, "{}", build.file);
                assert!(build.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()));
                assert!(build.bytes > 0, "{}", build.file);
            }
        }
    }
}
