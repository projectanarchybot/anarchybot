//! What a program driven through a pipe is, on any system.

use tokio::process::ChildStderr;

use crate::process::Tree;

/// A program and both ends the server holds to it.
#[derive(Debug)]
pub struct Driven<Input, Output> {
    pub tree: Tree,
    pub input: Input,
    pub output: Output,
    pub errors: ChildStderr,
}
