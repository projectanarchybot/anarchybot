//! Puts the built files of the screen inside the program, when `ANARCHY_WEB` says where they are.
//! Without it the program has none, and reads them from the folder of `--web`. On Windows,
//! `ANARCHY_ICON` names the compiled resource with the icon the programs carry.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-env-changed=ANARCHY_ICON");
    if let Some(icon) = env::var_os("ANARCHY_ICON") {
        let icon = fs::canonicalize(icon)?;
        println!("cargo::rerun-if-changed={}", icon.display());
        println!("cargo::rustc-link-arg-bins={}", icon.display());
    }
    println!("cargo::rerun-if-env-changed=ANARCHY_WEB");
    let mut files = Vec::new();
    if let Some(web) = env::var_os("ANARCHY_WEB") {
        let web = fs::canonicalize(web)?;
        println!("cargo::rerun-if-changed={}", web.display());
        collect(&web, &web, &mut files)?;
    }
    // Looked up by halves.
    files.sort();
    let out = env::var_os("OUT_DIR").ok_or(io::ErrorKind::NotFound)?;
    let mut table = fs::File::create(PathBuf::from(out).join("screen.rs"))?;
    writeln!(table, "&[")?;
    for (name, path) in files {
        writeln!(table, "({name:?}, include_bytes!({path:?})),")?;
    }
    writeln!(table, "]")
}

fn collect(root: &Path, folder: &Path, files: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, files)?;
        } else if let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str) {
            // Asked for by the browser with the slash of addresses, on every system.
            files.push((name.replace('\\', "/"), path));
        }
    }
    Ok(())
}
