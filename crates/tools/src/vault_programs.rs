//! The official program of each password vault, brought from its maker when a vault is first
//! used, and there only once it is what was expected. Each file, with its size and sum, is the one
//! its maker publishes: <https://github.com/bitwarden/clients/releases>,
//! <https://proton.me/download/pass-cli/versions.json> and
//! <https://app-updates.agilebits.com/product_history/CLI2>, which gives no sums: those of
//! `op` were taken from the files themselves.

use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::AtomicU64,
};

use anarchy_platform::files;
use tokio_util::sync::CancellationToken;

use crate::{DownloadError, Http, VaultError, Wanted, archive, download};

#[derive(Debug, Clone, Copy)]
struct Build {
    program: &'static str,
    /// As in [`std::env::consts`].
    os: &'static str,
    arch: &'static str,
    address: &'static str,
    bytes: u64,
    sha256: &'static str,
}

const fn build(
    program: &'static str,
    os: &'static str,
    arch: &'static str,
    address: &'static str,
    bytes: u64,
    sha256: &'static str,
) -> Build {
    Build {
        program,
        os,
        arch,
        address,
        bytes,
        sha256,
    }
}

const BUILDS: &[Build] = &[
    build(
        "bw",
        "linux",
        "x86_64",
        "https://github.com/bitwarden/clients/releases/download/cli-v2026.11.2/bw-oss-linux-2026.11.2.zip",
        49_512_112,
        "c03ed7f6612a39e9850b53db9154358e301679a162b06f31acd428be3fa6bd88",
    ),
    build(
        "bw",
        "linux",
        "aarch64",
        "https://github.com/bitwarden/clients/releases/download/cli-v2026.11.2/bw-oss-linux-arm64-2026.11.2.zip",
        48_001_504,
        "77edb199cba34305152e1d145704d44d64e175870c67872a054ab4e041e48ebb",
    ),
    build(
        "bw",
        "macos",
        "x86_64",
        "https://github.com/bitwarden/clients/releases/download/cli-v2026.11.2/bw-oss-macos-2026.11.2.zip",
        47_916_660,
        "2297778036ae89b4f4c2e6e227a501c15a9683523e65f7299c6c60013e06a081",
    ),
    build(
        "bw",
        "macos",
        "aarch64",
        "https://github.com/bitwarden/clients/releases/download/cli-v2026.11.2/bw-oss-macos-arm64-2026.11.2.zip",
        45_645_812,
        "477495a420fe11d8b04dae4738410488d32e4722d7b65eb5040a98e8dcd5f8e0",
    ),
    build(
        "bw",
        "windows",
        "x86_64",
        "https://github.com/bitwarden/clients/releases/download/cli-v2026.11.2/bw-oss-windows-2026.11.2.zip",
        42_630_783,
        "3df4c909169089a7dae44e7b023ddf6a256720535129e1d105181ac728afcf5e",
    ),
    build(
        "op",
        "linux",
        "x86_64",
        "https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_linux_amd64_v2.44.0.zip",
        16_604_475,
        "1a4ee124f17d306bb280916be7cb51b0ff897944f776f2110d2d19b05b54824c",
    ),
    build(
        "op",
        "linux",
        "aarch64",
        "https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_linux_arm64_v2.44.0.zip",
        15_478_034,
        "8f16080e2a947bdc41b50c1169eb02c1b8a2aacda5a326ffbc67cc3833182c4a",
    ),
    build(
        "op",
        "macos",
        "x86_64",
        "https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_darwin_amd64_v2.44.0.zip",
        16_839_142,
        "a73a0a149320d5f8c46476518bcdd1e254e2aaf8328554988bb62ff359c19dea",
    ),
    build(
        "op",
        "macos",
        "aarch64",
        "https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_darwin_arm64_v2.44.0.zip",
        15_443_435,
        "b15f25d35c8738532ea9e3cc3fbdc53d69540e4bd7b54d2074fd561451a25f59",
    ),
    build(
        "op",
        "windows",
        "x86_64",
        "https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_windows_amd64_v2.44.0.zip",
        16_576_864,
        "cde9dc31e5f0807b1190b852f6c3a82856d2fdbc439637440dc4883c8a598aa3",
    ),
    build(
        "pass-cli",
        "linux",
        "x86_64",
        "https://proton.me/download/pass-cli/2.8.2/pass-cli-linux-x86_64",
        57_924_560,
        "c23dd5acb5acbc66a6a19741c2e3f36080e949c2e753e23ecf4ced95b8cbe555",
    ),
    build(
        "pass-cli",
        "linux",
        "aarch64",
        "https://proton.me/download/pass-cli/2.8.2/pass-cli-linux-aarch64",
        39_620_632,
        "ea1b91740b65e153b5bda44b1b30fab7a8a98af8be24c290cb2fcd688918e1b1",
    ),
    build(
        "pass-cli",
        "macos",
        "x86_64",
        "https://proton.me/download/pass-cli/2.8.2/pass-cli-macos-x86_64",
        45_136_080,
        "f269a7097bb7564f7b5fd00871a12a60791fba5af113d8e47c952531b544b5cc",
    ),
    build(
        "pass-cli",
        "macos",
        "aarch64",
        "https://proton.me/download/pass-cli/2.8.2/pass-cli-macos-aarch64",
        42_379_312,
        "2b1d382eb991326ade5fe34ce636e3f039332f9f50b0f5c16263633f47bbcdc9",
    ),
    build(
        "pass-cli",
        "windows",
        "x86_64",
        "https://proton.me/download/pass-cli/2.8.2/pass-cli-windows-x86_64.zip",
        16_549_489,
        "56601543582d0b8bc60f2296975b0b03b0f5a3df73eff6c4bbe84be3cfac7bc4",
    ),
];

/// The build of a program for where the server runs, when its maker publishes one.
fn build_of(program: &str) -> Option<&'static Build> {
    BUILDS.iter().find(|build| {
        build.program == program
            && build.os == std::env::consts::OS
            && build.arch == std::env::consts::ARCH
    })
}

/// The program of a vault inside `kept`, brought first when this version of it is not there.
pub(crate) async fn fetched(kept: &Path, program: &str) -> Result<PathBuf, VaultError> {
    let build = build_of(program).ok_or(VaultError::Missing)?;
    // A new version goes to a folder of its own, by the start of its sum.
    let folder = kept.join(format!("{program}-{}", &build.sha256[..12]));
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    let found = folder.join(&name);
    if found.is_file() {
        return Ok(found);
    }
    let not_kept = |error: io::Error| {
        eprintln!("anarchy: the program of a vault was not kept: {error}");
        VaultError::Missing
    };
    files::create_private_folder(kept).map_err(not_kept)?;
    let zipped = build.address.ends_with(".zip");
    let file = kept.join(if zipped {
        format!("{program}.zip")
    } else {
        format!("{program}.download")
    });
    let wanted = Wanted {
        address: build.address,
        bytes: Some(build.bytes),
        sha256: Some(build.sha256),
    };
    let http = Http::new().map_err(|_| VaultError::Unreachable)?;
    let (done, cancel) = (AtomicU64::new(0), CancellationToken::new());
    download(&http, wanted, &file, &done, &cancel)
        .await
        .map_err(|error| match error {
            DownloadError::Network => VaultError::Unreachable,
            error => {
                eprintln!("anarchy: the program of a vault did not arrive: {error}");
                VaultError::Missing
            }
        })?;
    // Made apart and moved whole, so that a cut one is never run.
    let apart = kept.join(format!("{program}.new"));
    let placed = tokio::task::spawn_blocking(move || place(&file, &apart, &folder, &name));
    placed
        .await
        .map_err(|_| VaultError::Missing)?
        .map_err(not_kept)?;
    Ok(found)
}

/// Puts what was downloaded in its folder: unpacked, or as the program it is.
fn place(file: &Path, apart: &Path, folder: &Path, name: &str) -> io::Result<()> {
    for old in [apart, folder] {
        match std::fs::remove_dir_all(old) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    if file.extension().is_some_and(|kind| kind == "zip") {
        archive::unpack(file, apart)?;
        std::fs::remove_file(file)?;
    } else {
        files::create_private_folder(apart)?;
        std::fs::rename(file, apart.join(name))?;
    }
    files::set_mode(&apart.join(name), 0o700)?;
    std::fs::rename(apart, folder)
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn every_program_has_a_build_with_a_size_and_a_sum() -> Result<()> {
        for build in BUILDS {
            ensure!(build.address.starts_with("https://"), "{}", build.address);
            ensure!(build.bytes > 0, "{}", build.address);
            ensure!(build.sha256.len() == 64, "{}", build.address);
            ensure!(build.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()));
        }
        for program in ["op", "bw", "pass-cli"] {
            ensure!(build_of(program).is_some(), "{program}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn one_already_there_is_not_asked_for_again() -> Result<()> {
        let kept = tempfile::tempdir()?;
        let build = build_of("op").ok_or(VaultError::Missing)?;
        let folder = kept.path().join(format!("op-{}", &build.sha256[..12]));
        std::fs::create_dir_all(&folder)?;
        let there = folder.join(format!("op{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&there, "")?;

        ensure!(fetched(kept.path(), "op").await? == there);
        Ok(())
    }
}
