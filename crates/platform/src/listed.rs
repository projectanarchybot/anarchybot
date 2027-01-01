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

impl Listed {
    /// One line of a list told by another program, with tabs between: the pid, the parent, the
    /// seconds and the command. No group.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.splitn(4, '\t');
        Some(Self {
            pid: fields.next()?.parse().ok()?,
            parent: fields.next()?.parse().ok()?,
            group: None,
            seconds: fields.next()?.parse().ok()?,
            command: fields.next()?.trim().to_owned(),
        })
    }

    /// As [`parse`](Self::parse) reads it back.
    #[must_use]
    pub fn line(&self) -> String {
        let command = self.command.replace(['\t', '\r', '\n'], " ");
        format!("{}\t{}\t{}\t{command}", self.pid, self.parent, self.seconds)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn a_line_is_read_back_and_never_becomes_two() -> Result<()> {
        let listed = Listed {
            pid: 7,
            parent: 3,
            group: None,
            seconds: 12,
            command: "powershell -c \"a\nb\tc\"".to_owned(),
        };

        let line = listed.line();

        assert!(!line.contains('\n'));
        let read = Listed::parse(&line).context("not read")?;
        assert_eq!((read.pid, read.parent, read.seconds), (7, 3, 12));
        assert_eq!(read.command, "powershell -c \"a b c\"");
        Ok(())
    }
}
