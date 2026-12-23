/// A process of this machine, as the system tells of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub pid: u32,
    pub parent: u32,
    /// The process group, where there is such a thing.
    pub group: Option<u32>,
    /// How long it has been running.
    pub seconds: u64,
    /// The program and what it was given.
    pub command: String,
}
