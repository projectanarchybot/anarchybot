//! The tools we know: what each one is, where its makers publish it and how it is started in the
//! protocol. Only what was read on their own pages, whose addresses are beside each.

use crate::account_entry::Way;

/// Where the makers say which version is the latest.
#[derive(Debug, Clone, Copy)]
pub(super) enum Source {
    /// The releases of a repository on GitHub, which give the size and the sum of each file.
    GitHub(&'static str),
    /// The files of Kimi, with a list of sums for each version.
    Kimi,
    /// The files of Antigravity, with a manifest for each system of the newest one.
    Antigravity,
}

/// The file of one system and processor.
#[derive(Debug, Clone, Copy)]
pub(super) struct Build {
    /// As in [`std::env::consts`].
    pub os: &'static str,
    pub arch: &'static str,
    pub file: &'static str,
    pub bytes: u64,
    pub sum: &'static str,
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
    /// How it signs in on a page of its maker, with no terminal. None: it only asks in a
    /// terminal or takes a key from outside, and is not offered.
    pub sign_in: Option<SignIn>,
    pub builds: &'static [Build],
}

/// The words that sign a tool in, and how what it prints is read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SignIn {
    pub words: &'static [&'static str],
    pub way: Way,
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
            // Its file carries the folder of the build, which the version alone does not say.
            Self::Antigravity => format!("{ANTIGRAVITY_FILES}/{file}"),
        }
    }

    /// Where it comes from, as the person is told.
    pub(super) fn host(self) -> &'static str {
        match self {
            Self::GitHub(_) => "github.com",
            Self::Kimi => "code.kimi.com",
            Self::Antigravity => "antigravity.google",
        }
    }
}

/// The installer of its maker, <https://antigravity.google/cli/install.sh>, says where its files
/// and the manifest of the newest one are.
pub(super) const ANTIGRAVITY_FILES: &str =
    "https://storage.googleapis.com/antigravity-public/antigravity-cli";
pub(super) const ANTIGRAVITY_MANIFESTS: &str =
    "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests";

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
    sum: &'static str,
) -> Build {
    Build {
        os,
        arch,
        file,
        bytes,
        sum,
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
        sign_in: None,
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
        // Its own service, Zen and Go, by a code on its page. `--standalone` keeps no service of
        // its own running behind.
        sign_in: Some(SignIn {
            words: &[
                "auth",
                "login",
                "opencode",
                "--method",
                "device",
                "--standalone",
            ],
            way: Way {
                hosts: &["opencode.ai"],
                asks: "enter code",
                takes_code: false,
            },
        }),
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
        sign_in: None,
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
        sign_in: None,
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
        sign_in: Some(SignIn {
            words: &["login"],
            way: Way {
                hosts: &[
                    "www.kimi.com",
                    "kimi.com",
                    "auth.kimi.com",
                    "www.kimi.ai",
                    "kimi.ai",
                    "auth.kimi.ai",
                ],
                asks: "enter code",
                takes_code: false,
            },
        }),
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
    // <https://antigravity.google/docs/ide/extensions/acp/>: `agy acp`, which asks before it acts.
    // `agy login --no-browser` gives a link and takes the code of the page
    // (<https://antigravity.google/docs/install/>); the variable is in
    // <https://antigravity.google/docs/cli/troubleshooting/>.
    Listed {
        id: "antigravity",
        name: "Antigravity",
        // Google's own terms: nothing to name as a licence of free software.
        licence: "",
        source: Source::Antigravity,
        version: "1.6.7",
        program: Some(["antigravity", "agy.exe"]),
        script: None,
        args: &["acp"],
        env: &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")],
        sign_in: Some(SignIn {
            words: &["login", "--no-browser"],
            way: Way {
                hosts: &["accounts.google.com"],
                asks: "code",
                takes_code: true,
            },
        }),
        builds: &[
            build(
                "linux",
                "x86_64",
                "1.6.7-6098544143237120/linux-x64/cli_linux_x64.tar.gz",
                134_345_772,
                "2de21550d8eebf98b21e7c5bbb430dadece3dc66a1ae021cab3feeab2fe42b76fc5729f446f4d7158f645225034b78465dcbdbcda4b7cab20500744de58fba6b",
            ),
            build(
                "linux",
                "aarch64",
                "1.6.7-6098544143237120/linux-arm/cli_linux_arm64.tar.gz",
                123_202_706,
                "07912ba513449f8804faf28dccf258482a104121f1c661f517f61dba1518533abcccef3451ef7b0463648a7260745ef2f088964a1c2de82d9727aacbab57eddd",
            ),
            build(
                "windows",
                "x86_64",
                "1.6.7-6098544143237120/windows-x64/cli_windows_x64.exe",
                336_719_392,
                "59bcd55817b88e2a499e709ee45aafe8fcd79e29f5f81c160ccf292e1229e027e25923e715b7b53ac0453b1b8580a5e7ea7312ba5c6455a3018cd072d7e9f11a",
            ),
            build(
                "windows",
                "aarch64",
                "1.6.7-6098544143237120/windows-arm/cli_windows_arm64.exe",
                312_442_704,
                "993ec08f5e94b532322a163f1ce8ea65c94d8329d0aa5265e27db668d4e8d92362328c21279f60bc1dfb30d913de496969889e76b9f78c83cb2d7c78164a5f9f",
            ),
            build(
                "macos",
                "x86_64",
                "1.6.7-6098544143237120/darwin-x64/cli_mac_x64.tar.gz",
                123_151_297,
                "82f23d448283f92bc55569731d0359e24e7fae4124fda866a28785f86b832ab2c68206b0227d46fdab07190d3b20f7ce9855b994ee0f98f7deaa0d7665f49144",
            ),
            build(
                "macos",
                "aarch64",
                "1.6.7-6098544143237120/darwin-arm/cli_mac_arm64.tar.gz",
                114_588_436,
                "09abca1355013b26cc7a711bd058c5a21318e4ba1a2f29dcef569bb3901e576088f3bcdcc30a0d680e43ce419aad9db336d89226582b897930c570ea68a75852",
            ),
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    // It catches a tool offered that a computer without Node could install and never start.
    #[test]
    fn what_is_offered_brings_its_own_program() {
        for listed in LIST.iter().filter(|listed| listed.sign_in.is_some()) {
            assert!(listed.program.is_some(), "{}", listed.id);
        }
    }

    #[test]
    fn every_file_has_a_size_and_a_sum() {
        for listed in LIST {
            for build in listed.builds {
                assert!([64, 128].contains(&build.sum.len()), "{}", build.file);
                assert!(build.sum.bytes().all(|byte| byte.is_ascii_hexdigit()));
                assert!(build.bytes > 0, "{}", build.file);
            }
        }
    }
}
