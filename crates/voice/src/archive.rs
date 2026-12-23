//! The one program inside the archive its makers publish, packed in the way of each system.

use std::io::{self, Read};

#[cfg_attr(unix, path = "archive/tar.rs")]
#[cfg_attr(windows, path = "archive/zip.rs")]
mod packed;

pub(crate) use packed::entry;

/// What is done with the file once it is found.
pub(crate) type Take<'a> = &'a mut dyn FnMut(&mut dyn Read) -> io::Result<()>;
