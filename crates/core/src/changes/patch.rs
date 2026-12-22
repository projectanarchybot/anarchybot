//! Reads what `git diff-tree -z --raw --patch` writes.

use serde::Serialize;

/// Lines of one file, and of all of them together, told to every tab with the changes.
const MOST_LINES_OF_FILE: usize = 2000;
const MOST_LINES: usize = 3000;
/// Characters shown of one line.
const LONGEST_LINE: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileChange {
    pub path: String,
    /// What it was called before, when it was renamed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub added: u32,
    pub removed: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// Binary or too big: named, and not opened.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opaque: bool,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    /// In the file as it is now, or as it was for a removed line.
    pub number: u32,
    pub kind: LineKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Same,
    Added,
    Removed,
}

/// The files of a patch. Every line of a `whole` file is kept: the size of a file that is opened
/// is already limited.
pub(super) fn files(output: &[u8], whole: bool) -> Vec<FileChange> {
    let mut rest = output;
    let mut files = Vec::new();
    // How many patches each file has: a change of type comes as a removal and an addition.
    let mut patches = Vec::new();
    while rest.first() == Some(&b':') {
        let mut field = || {
            let end = rest
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(rest.len());
            let field = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = rest.get(end + 1..).unwrap_or_default();
            field
        };
        let meta = field();
        let status = meta.rsplit(' ').next().unwrap_or_default();
        let first = field();
        let (from, path) = if status.starts_with('R') || status.starts_with('C') {
            (Some(first), field())
        } else {
            (None, first)
        };
        patches.push(if status == "T" { 2 } else { 1 });
        files.push(FileChange {
            path,
            from,
            added: 0,
            removed: 0,
            deleted: status == "D",
            opaque: false,
            lines: Vec::new(),
        });
    }
    let text = String::from_utf8_lossy(rest.strip_prefix(&[0]).unwrap_or(rest));
    let mut lines = text.split('\n').peekable();
    let (mut left, of_file) = if whole {
        (usize::MAX, usize::MAX)
    } else {
        (MOST_LINES, MOST_LINES_OF_FILE)
    };
    for (file, patches) in files.iter_mut().zip(patches) {
        for _ in 0..patches {
            // The line that opens this patch.
            lines.next();
            let mut at = None;
            while let Some(line) = lines.next_if(|line| !line.starts_with("diff --git ")) {
                if let Some(hunk) = line.strip_prefix("@@ ") {
                    at = Some(starts(hunk));
                } else if let Some((old, new)) = &mut at {
                    let Some((sign, text)) = line.split_at_checked(1) else {
                        continue;
                    };
                    let (number, kind) = match sign {
                        "+" => {
                            file.added += 1;
                            *new += 1;
                            (*new - 1, LineKind::Added)
                        }
                        "-" => {
                            file.removed += 1;
                            *old += 1;
                            (*old - 1, LineKind::Removed)
                        }
                        " " => {
                            *old += 1;
                            *new += 1;
                            (*new - 1, LineKind::Same)
                        }
                        _ => continue,
                    };
                    if left > 0 && file.lines.len() < of_file {
                        left -= 1;
                        file.lines.push(DiffLine {
                            number,
                            kind,
                            text: text.chars().take(LONGEST_LINE).collect(),
                        });
                    }
                } else if line.starts_with("Binary files ") {
                    file.opaque = true;
                }
            }
        }
    }
    files
}

/// The first line of each side of a hunk, from `-3,4 +3,5 @@`.
fn starts(hunk: &str) -> (u32, u32) {
    let mut sides = hunk.split(' ').map(|side| {
        let number = side.get(1..).and_then(|side| side.split(',').next());
        number.and_then(|number| number.parse().ok()).unwrap_or(0)
    });
    (sides.next().unwrap_or(0), sides.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(number: u32, kind: LineKind, text: &str) -> DiffLine {
        DiffLine {
            number,
            kind,
            text: text.to_owned(),
        }
    }

    #[test]
    fn reads_renames_binaries_and_line_numbers() {
        let output = b":100644 100644 a b R090\0old name\0new\0:000000 100644 0 c A\0image\0\0\
diff --git a/old name b/new\nsimilarity index 90%\n--- a/old name\n+++ b/new\n\
@@ -2,2 +2,2 @@ fn x\n same\n-gone\n+came\n\\ No newline at end of file\n\
diff --git a/image b/image\nnew file mode 100644\nBinary files /dev/null and b/image differ\n";

        let files = files(output, false);
        let [renamed, image] = files.as_slice() else {
            return assert_eq!(files.len(), 2);
        };

        assert_eq!(renamed.from.as_deref(), Some("old name"));
        assert_eq!(
            (renamed.path.as_str(), renamed.added, renamed.removed),
            ("new", 1, 1)
        );
        assert_eq!(
            renamed.lines,
            [
                line(2, LineKind::Same, "same"),
                line(3, LineKind::Removed, "gone"),
                line(3, LineKind::Added, "came"),
            ]
        );
        assert_eq!((image.opaque, image.lines.len()), (true, 0));
    }
}
