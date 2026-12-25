//! Reads what a server tells of the pieces of a message (`BODYSTRUCTURE`): which ones there are,
//! their type and size, and whether they are files, without bringing any of them.

use super::MailError;

/// How deep pieces inside pieces are followed.
const MOST_DEEP: usize = 20;
/// Pieces told of one message.
const MOST_PARTS: usize = 200;

/// One piece of a message that holds no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// How it is asked for, such as `2.1`; empty for a message that is a single piece.
    pub section: String,
    /// Its type, in lower case, such as `application/pdf`.
    pub kind: String,
    /// The size as it is kept by the server, still encoded.
    pub size: u64,
    /// It is meant to be kept apart, and not read as the message.
    pub attachment: bool,
    /// Its name was told.
    pub named: bool,
    /// What the text of the message calls it by, to draw it inside.
    pub content_id: Option<String>,
}

#[derive(Debug)]
enum Node {
    List(Vec<Node>),
    Text(String),
    Nil,
}

impl Node {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    fn list(&self) -> &[Node] {
        match self {
            Self::List(all) => all,
            _ => &[],
        }
    }
}

struct Reader<'a> {
    rest: &'a str,
    literals: std::slice::Iter<'a, Vec<u8>>,
    nodes: usize,
}

impl Reader<'_> {
    fn next(&mut self, deep: usize) -> Option<Node> {
        self.rest = self.rest.trim_start();
        self.nodes += 1;
        if deep > MOST_DEEP * 3 || self.nodes > MOST_PARTS * 40 {
            return None;
        }
        let first = self.rest.chars().next()?;
        match first {
            '(' => {
                self.rest = &self.rest[1..];
                let mut all = Vec::new();
                loop {
                    self.rest = self.rest.trim_start();
                    if let Some(rest) = self.rest.strip_prefix(')') {
                        self.rest = rest;
                        return Some(Node::List(all));
                    }
                    all.push(self.next(deep + 1)?);
                }
            }
            '"' => {
                let mut text = String::new();
                let mut chars = self.rest[1..].char_indices();
                loop {
                    match chars.next()? {
                        (_, '\\') => text.push(chars.next()?.1),
                        (at, '"') => {
                            self.rest = &self.rest[at + 2..];
                            return Some(Node::Text(text));
                        }
                        (_, one) => text.push(one),
                    }
                }
            }
            '\0' => {
                self.rest = &self.rest[1..];
                let literal = self.literals.next()?;
                Some(Node::Text(String::from_utf8_lossy(literal).into_owned()))
            }
            ')' => None,
            _ => {
                let end = self.rest.find([' ', ')', '(']).unwrap_or(self.rest.len());
                let (atom, rest) = self.rest.split_at(end);
                self.rest = rest;
                Some(match atom.eq_ignore_ascii_case("NIL") {
                    true => Node::Nil,
                    false => Node::Text(atom.to_owned()),
                })
            }
        }
    }
}

/// Whether a list of `name value` pairs has this name, in any of the ways a name may be split.
fn has_name(pairs: &Node) -> bool {
    pairs.list().chunks(2).any(|pair| {
        let name = pair.first().and_then(Node::text).unwrap_or_default();
        let name = name.split('*').next().unwrap_or_default();
        name.eq_ignore_ascii_case("name") || name.eq_ignore_ascii_case("filename")
    })
}

fn leaf(fields: &[Node], section: String) -> Option<Part> {
    let text = |at: usize| fields.get(at).and_then(Node::text).unwrap_or_default();
    let (main, sub) = (text(0).to_ascii_lowercase(), text(1).to_ascii_lowercase());
    // Where the disposition is depends on the type: text and messages tell more before it.
    let at = match (main.as_str(), sub.as_str()) {
        ("text", _) => 9,
        ("message", "rfc822") => 11,
        _ => 8,
    };
    let disposition = fields.get(at).map(Node::list).unwrap_or_default();
    let how = disposition.first().and_then(Node::text).unwrap_or_default();
    let named = fields.get(2).is_some_and(has_name)
        || disposition.get(1).is_some_and(has_name)
        || (main == "message" && sub == "rfc822");
    let content_id = fields
        .get(3)
        .and_then(Node::text)
        .map(|id| id.trim_matches(['<', '>']).to_owned())
        .filter(|id| !id.is_empty());
    Some(Part {
        section,
        size: text(6).parse().ok()?,
        attachment: how.eq_ignore_ascii_case("attachment"),
        named,
        content_id,
        kind: format!("{main}/{sub}"),
    })
}

fn walk(node: &Node, section: &str, deep: usize, into: &mut Vec<Part>) -> Option<()> {
    let fields = node.list();
    if deep > MOST_DEEP || into.len() >= MOST_PARTS {
        return None;
    }
    if matches!(fields.first(), Some(Node::List(_))) {
        // Pieces one after another, then what kind of set they are.
        let children = fields.iter().take_while(|one| matches!(one, Node::List(_)));
        for (number, child) in (1..).zip(children) {
            let section = match section {
                "" => number.to_string(),
                outer => format!("{outer}.{number}"),
            };
            walk(child, &section, deep + 1, into)?;
        }
    } else {
        into.push(leaf(fields, section.to_owned())?);
    }
    Some(())
}

/// The pieces of what follows `BODYSTRUCTURE` in an answer, with the literals it carried.
pub(super) fn parts(told: &str, literals: &[Vec<u8>]) -> Result<Vec<Part>, MailError> {
    let mut reader = Reader {
        rest: told,
        literals: literals.iter(),
        nodes: 0,
    };
    let tree = reader.next(0).ok_or(MailError::Unreadable)?;
    let mut found = Vec::new();
    walk(&tree, "", 0, &mut found).ok_or(MailError::Unreadable)?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn a_letter_with_files_is_told_apart_from_its_words() -> Result<()> {
        let told = "((\"TEXT\" \"PLAIN\" (\"CHARSET\" \"utf-8\") NIL NIL \"7BIT\" 12 1)\
            (\"TEXT\" \"HTML\" NIL NIL NIL \"7BIT\" 30 1 NIL (\"INLINE\" NIL)) \
            \"ALTERNATIVE\")(\"APPLICATION\" \"PDF\" NIL NIL NIL \"BASE64\" 4000 NIL \
            (\"ATTACHMENT\" (\"FILENAME\" \0)))(\"IMAGE\" \"PNG\" NIL \"<logo@a>\" NIL \
            \"BASE64\" 100 NIL (\"INLINE\" NIL)) \"MIXED\") UID 4)";
        // The whole of it is a list of the sets and the pieces.
        let told = format!("({told}");
        let found = parts(&told, &[b"a\"b.pdf".to_vec()])?;

        let read: Vec<_> = found
            .iter()
            .map(|part| (part.section.as_str(), part.kind.as_str(), part.named))
            .collect();
        assert_eq!(
            read,
            [
                ("1.1", "text/plain", false),
                ("1.2", "text/html", false),
                ("2", "application/pdf", true),
                ("3", "image/png", false),
            ]
        );
        assert!(found[2].attachment && !found[3].attachment);
        assert_eq!(found[3].content_id.as_deref(), Some("logo@a"));
        Ok(())
    }

    #[test]
    fn what_cannot_be_read_is_refused_without_falling() {
        for told in ["", "(", "((((", "(\"TEXT\" \"PLAIN\")", &"(".repeat(10_000)] {
            assert!(parts(told, &[]).is_err(), "{told:.20}");
        }
    }
}
