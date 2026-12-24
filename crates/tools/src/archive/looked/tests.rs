use std::{io::Write as _, time::Instant};

use anyhow::{Context, Result, ensure};
use zip::{
    CompressionMethod, ZipWriter, unstable::write::FileOptionsExt, write::SimpleFileOptions,
};

use super::*;

/// An archive written by `fill` in a folder that goes with the test.
fn archive(
    fill: impl FnOnce(&mut ZipWriter<File>) -> Result<()>,
) -> Result<(tempfile::TempDir, PathBuf)> {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("a.zip");
    let mut zip = ZipWriter::new(File::create(&path)?);
    fill(&mut zip)?;
    zip.finish()?;
    Ok((folder, path))
}

fn put(zip: &mut ZipWriter<File>, name: &str, content: &[u8]) -> Result<()> {
    zip.start_file(name, SimpleFileOptions::default())?;
    zip.write_all(content)?;
    Ok(())
}

fn refusal(result: io::Result<impl std::fmt::Debug>) -> Result<Refusal> {
    let error = result.err().context("it was opened")?;
    let inner = error.get_ref().context("no reason")?;
    inner.downcast_ref().copied().context("another reason")
}

#[test]
fn what_is_inside_is_listed_and_one_file_of_it_read() -> Result<()> {
    let (_folder, path) = archive(|zip| {
        zip.add_directory("notes", SimpleFileOptions::default())?;
        put(zip, "notes/one.txt", b"first")?;
        put(zip, "two.csv", b"a;b")
    })?;

    let names: Vec<_> = contents(&path)?.into_iter().map(|one| one.name).collect();

    ensure!(names == ["notes/one.txt", "two.csv"], "{names:?}");
    ensure!(read(&path, "notes/one.txt")? == b"first");
    ensure!(read(&path, "three.txt").is_err());
    Ok(())
}

#[test]
fn more_files_than_the_bound_open_nothing() -> Result<()> {
    let (_folder, path) =
        archive(|zip| (0..=MOST_FILES).try_for_each(|one| put(zip, &format!("{one}.txt"), b"")))?;

    ensure!(refusal(contents(&path))? == Refusal::TooMany);
    Ok(())
}

#[test]
fn more_than_the_bound_once_opened_opens_nothing() -> Result<()> {
    // Each just small enough not to be taken for a bomb by its ratio.
    let piece = vec![0; usize::try_from(RATIO_FROM)?];
    let pieces = MOST_OPENED / RATIO_FROM + 1;
    let (_folder, path) =
        archive(|zip| (0..pieces).try_for_each(|one| put(zip, &format!("{one}.bin"), &piece)))?;

    ensure!(refusal(contents(&path))? == Refusal::TooLarge);
    Ok(())
}

#[test]
fn a_bomb_opens_nothing() -> Result<()> {
    let (_folder, path) = archive(|zip| put(zip, "zeros", &vec![0; 20 * 1024 * 1024]))?;

    ensure!(refusal(contents(&path))? == Refusal::Bomb);
    ensure!(refusal(read(&path, "zeros"))? == Refusal::Bomb);
    Ok(())
}

#[test]
fn a_file_too_large_to_read_is_listed_and_not_read() -> Result<()> {
    let size = usize::try_from(LARGEST_ENTRY)? + 1;
    let (_folder, path) = archive(|zip| {
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("big.bin", stored)?;
        zip.write_all(&vec![0; size])?;
        Ok(())
    })?;

    ensure!(contents(&path)?.len() == 1);
    ensure!(refusal(read(&path, "big.bin"))? == Refusal::TooLarge);
    Ok(())
}

#[test]
fn names_that_leave_and_links_are_listed_and_never_read() -> Result<()> {
    let (folder, path) = archive(|zip| {
        put(zip, "../out.txt", b"x")?;
        put(zip, "/etc/passwd", b"x")?;
        zip.add_symlink("link", "/etc/passwd", SimpleFileOptions::default())?;
        Ok(())
    })?;

    let found = contents(&path)?;

    ensure!(found.len() == 3);
    for entry in found {
        ensure!(entry.kind == EntryKind::Elsewhere, "{}", entry.name);
        ensure!(refusal(read(&path, &entry.name))? == Refusal::Elsewhere);
    }
    ensure!(!folder.path().join("out.txt").exists());
    Ok(())
}

#[test]
fn an_archive_inside_is_only_listed() -> Result<()> {
    let (_folder, path) = archive(|zip| put(zip, "more/inner.ZIP", b"PK"))?;

    let found = contents(&path)?;

    ensure!(found.first().map(|one| one.kind) == Some(EntryKind::Archive));
    ensure!(refusal(read(&path, "more/inner.ZIP"))? == Refusal::Archive);
    Ok(())
}

#[test]
fn a_locked_file_is_listed_and_said_to_be_locked() -> Result<()> {
    let (_folder, path) = archive(|zip| {
        let locked = SimpleFileOptions::default().with_deprecated_encryption(b"secret");
        zip.start_file("secret.txt", locked?)?;
        zip.write_all(b"x")?;
        put(zip, "open.txt", b"y")
    })?;

    let kinds: Vec<_> = contents(&path)?.into_iter().map(|one| one.kind).collect();

    ensure!(kinds == [EntryKind::Locked, EntryKind::File]);
    ensure!(refusal(read(&path, "secret.txt"))? == Refusal::Locked);
    ensure!(read(&path, "open.txt")? == b"y");
    Ok(())
}

/// The measure asked for: a thousand files listed, and one of them read.
#[test]
fn a_thousand_files_are_listed_quickly() -> Result<()> {
    let text = "a line of a note\n".repeat(200);
    let (_folder, path) = archive(|zip| {
        (0..1_000).try_for_each(|one| put(zip, &format!("notes/{one}.txt"), text.as_bytes()))
    })?;

    let start = Instant::now();
    ensure!(contents(&path)?.len() == 1_000);
    let listed = start.elapsed();
    let start = Instant::now();
    ensure!(read(&path, "notes/999.txt")?.len() == text.len());
    let read = start.elapsed();

    // Past the capture of the tests, so that the log of a passing run has the figures.
    writeln!(
        io::stderr(),
        "MEASURE zip of 1000 files: listed in {listed:?}, one read in {read:?}"
    )?;
    ensure!(listed.as_secs() < 2 && read.as_secs() < 2);
    Ok(())
}
