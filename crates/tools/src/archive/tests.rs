use std::io::Write as _;

use anyhow::{Result, ensure};
use flate2::{Compression, write::GzEncoder};
use tar::{Builder, EntryType, Header};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::*;

fn zip_of(path: &Path, files: &[(&str, &str)]) -> Result<()> {
    let mut zip = ZipWriter::new(File::create(path)?);
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default())?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

/// A `.tar.gz` of files that run, and of links by name and target. Names are written as given,
/// which a library would not let pass.
fn tar_of(path: &Path, files: &[(&str, &str)], links: &[(&str, &str)]) -> Result<()> {
    let mut tar = Builder::new(GzEncoder::new(File::create(path)?, Compression::fast()));
    let header = |name: &str, kind: EntryType, size: usize| {
        let mut header = Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(kind);
        header.set_mode(0o755);
        header.set_size(size as u64);
        header
    };
    for (name, content) in files {
        let mut head = header(name, EntryType::Regular, content.len());
        head.set_cksum();
        tar.append(&head, content.as_bytes())?;
    }
    for (name, target) in links {
        let mut head = header(name, EntryType::Symlink, 0);
        head.as_old_mut().linkname[..target.len()].copy_from_slice(target.as_bytes());
        head.set_cksum();
        tar.append(&head, io::empty())?;
    }
    tar.into_inner()?.finish()?;
    Ok(())
}

#[test]
fn only_the_file_asked_for_is_taken_out_wherever_it_is() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let packed = folder.path().join("a.zip");
    zip_of(&packed, &[("one/LICENSE", "no"), ("one/tool.exe", "yes")])?;

    let mut taken = String::new();
    entry(&packed, "tool.exe", &mut |entry| {
        entry.read_to_string(&mut taken).map(drop)
    })?;

    ensure!(taken == "yes");
    ensure!(entry(&packed, "other.exe", &mut |_| Ok(())).is_err());
    Ok(())
}

#[test]
fn all_of_it_is_unpacked_below_the_folder() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let (zipped, tarred) = (folder.path().join("a.zip"), folder.path().join("a.tar.gz"));
    let files = [("./bin/tool", "run"), ("lib/notes.txt", "read")];
    zip_of(&zipped, &files)?;
    tar_of(&tarred, &files, &[])?;
    for (archive, into) in [(zipped, "one"), (tarred, "two")] {
        let into = folder.path().join(into);
        unpack(&archive, &into)?;
        ensure!(fs::read_to_string(into.join("bin/tool"))? == "run");
        ensure!(fs::read_to_string(into.join("lib/notes.txt"))? == "read");
    }
    Ok(())
}

#[test]
fn nothing_that_leads_elsewhere_is_unpacked() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let outside = folder.path().join("out");
    for name in ["../out", "a/../../out", "/tmp/out"] {
        let archive = folder.path().join("a.tar.gz");
        tar_of(&archive, &[(name, "x")], &[])?;
        ensure!(
            unpack(&archive, &folder.path().join("into")).is_err(),
            "{name}"
        );
        fs::remove_dir_all(folder.path().join("into"))?;
    }
    for (name, target) in [
        ("a", "../out"),
        ("b/c", "../../out"),
        ("d", "/etc"),
        ("e", "f/.."),
    ] {
        let archive = folder.path().join("a.tar.gz");
        tar_of(&archive, &[], &[(name, target)])?;
        ensure!(
            unpack(&archive, &folder.path().join("into")).is_err(),
            "{target}"
        );
        fs::remove_dir_all(folder.path().join("into"))?;
    }
    ensure!(!outside.exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_that_stays_inside_is_made() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let archive = folder.path().join("a.tar.gz");
    tar_of(
        &archive,
        &[("lib/npm.js", "go")],
        &[("bin/npm", "../lib/npm.js")],
    )?;
    let into = folder.path().join("into");

    unpack(&archive, &into)?;

    ensure!(fs::read_to_string(into.join("bin/npm"))? == "go");
    Ok(())
}

/// The browser of macOS comes as a `.zip` whose frameworks are reached by links.
#[cfg(unix)]
#[test]
fn a_link_of_a_zip_is_made_by_the_same_rule() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let linked = |to: &str, archive: &Path| -> Result<()> {
        let mut zip = ZipWriter::new(File::create(archive)?);
        zip.start_file("lib/1/core.so", SimpleFileOptions::default())?;
        zip.write_all(b"go")?;
        zip.add_symlink("lib/current", to, SimpleFileOptions::default())?;
        zip.finish()?;
        Ok(())
    };
    let (good, bad) = (
        folder.path().join("good.zip"),
        folder.path().join("bad.zip"),
    );
    linked("1", &good)?;
    linked("../../out", &bad)?;

    let into = folder.path().join("into");
    unpack(&good, &into)?;
    ensure!(fs::read_link(into.join("lib/current"))? == Path::new("1"));
    ensure!(fs::read_to_string(into.join("lib/current/core.so"))? == "go");
    ensure!(unpack(&bad, &folder.path().join("other")).is_err());
    Ok(())
}
