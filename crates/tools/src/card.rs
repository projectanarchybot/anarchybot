//! What a page says of itself, for the card of a link: its title and a line about it. Only the
//! start of it is read, in little time, with no cookie, and nothing of it is run.

use std::time::Duration;

use serde::Serialize;

use crate::{Address, Fetcher, text::is_hidden};

/// For the whole look, redirects apart.
const PATIENCE: Duration = Duration::from_secs(6);
/// The head of a page is at its start.
const LOOKED_AT: usize = 256 * 1024;
const LONGEST_TITLE: usize = 120;
const LONGEST_LINE: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkCard {
    pub title: String,
    /// Empty when the page says none.
    pub description: String,
}

/// The card of a page. `None` when it cannot be reached or names itself nothing.
pub async fn link_card(fetcher: &Fetcher, address: &Address) -> Option<LinkCard> {
    let fetcher = fetcher.glancing(PATIENCE, LOOKED_AT);
    let headers = [("accept", "text/html")];
    let page = fetcher
        .send("GET", address, &headers, "", None)
        .await
        .ok()?;
    (page.status == 200).then(|| read_card(&page.body))?
}

fn read_card(page: &str) -> Option<LinkCard> {
    let mut title = None;
    let mut shared = None;
    let mut description = None;
    for tag in page.split('<').skip(1) {
        let name = tag
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        if name.eq_ignore_ascii_case("meta") {
            let inside = tag.split('>').next().unwrap_or_default();
            let kind = attribute(inside, "property").or_else(|| attribute(inside, "name"));
            let content = attribute(inside, "content");
            match (kind.as_deref(), content) {
                (Some("og:title"), Some(content)) => shared = Some(content),
                (Some("og:description"), Some(content)) => description = Some(content),
                (Some("description"), Some(content)) => {
                    description.get_or_insert(content);
                }
                _ => {}
            }
        } else if name.eq_ignore_ascii_case("title") && title.is_none() {
            title = tag.split_once('>').map(|(_, said)| said.to_owned());
        } else if name.eq_ignore_ascii_case("body") {
            break;
        }
    }
    let title = shown(&shared.or(title)?, LONGEST_TITLE);
    (!title.is_empty()).then(|| LinkCard {
        title,
        description: shown(&description.unwrap_or_default(), LONGEST_LINE),
    })
}

/// The value of an attribute written between quotes.
fn attribute(tag: &str, wanted: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(wanted) {
        let at = from + found;
        from = at + wanted.len();
        let starts = lower[..at].ends_with(|c: char| c.is_ascii_whitespace());
        let Some(value) = tag[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        if let Some(quote) = quote
            && starts
        {
            return value[1..]
                .split_once(quote)
                .map(|(value, _)| value.to_owned());
        }
    }
    None
}

/// As it is read: one line, the common entities said, nothing hidden and cut to fit.
fn shown(text: &str, most: usize) -> String {
    let text = text.split("</").next().unwrap_or_default();
    let text = [
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#x27;", "'"),
        ("&apos;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        // Last, or it would make entities of what is only text.
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (entity, said)| {
        text.replace(entity, said)
    });
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .chars()
        .filter(|c| !is_hidden(*c))
        .take(most)
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    #[test]
    fn a_page_says_what_it_is() {
        let page = "<html><head><title>Antigo</title>
            <META content=\"Pousada &amp; Porto\" property=\"og:title\">
            <meta name='description' content='Quartos   perto\n da praia'></head>";
        assert_eq!(
            read_card(page),
            Some(LinkCard {
                title: "Pousada & Porto".to_owned(),
                description: "Quartos perto da praia".to_owned(),
            })
        );
        assert_eq!(read_card("<head></head><body><title>x</title>"), None);
    }

    #[test]
    fn a_title_of_a_megabyte_is_cut() {
        let page = format!("<title>{}</title>", "é".repeat(1024 * 1024));
        let cut = read_card(&page).map(|card| card.title.chars().count());
        assert_eq!(cut, Some(LONGEST_TITLE));
    }

    /// Answers every request with `head`, then `piece` for as long as it is read.
    async fn serving(head: &'static str, piece: &'static str) -> Result<Address> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut asked = [0; 1024];
                if stream.read(&mut asked).await.is_err() {
                    continue;
                }
                if stream.write_all(head.as_bytes()).await.is_ok() && !piece.is_empty() {
                    while stream.write_all(piece.as_bytes()).await.is_ok() {}
                }
            }
        });
        Address::parse(&format!("http://127.0.0.1:{port}/")).context("an address")
    }

    #[tokio::test]
    async fn a_page_that_never_ends_is_read_only_at_its_start() -> Result<()> {
        let head = "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n<title>Sem fim</title>";
        let address = serving(head, "<p>mais</p>").await?;
        let card = link_card(&Fetcher::new(false)?, &address).await;
        assert_eq!(card.map(|card| card.title).as_deref(), Some("Sem fim"));
        Ok(())
    }

    #[tokio::test]
    async fn a_server_on_the_web_never_looks_inside() -> Result<()> {
        let head = "HTTP/1.1 200 OK\r\ncontent-length: 17\r\n\r\n<title>x</title>\n";
        let address = serving(head, "").await?;
        assert_eq!(link_card(&Fetcher::new(true)?, &address).await, None);
        // Nor one at home where a cloud keeps keys, by a redirect.
        let head =
            "HTTP/1.1 302 Found\r\nlocation: http://169.254.169.254/\r\ncontent-length: 0\r\n\r\n";
        let address = serving(head, "").await?;
        assert_eq!(link_card(&Fetcher::new(false)?, &address).await, None);
        Ok(())
    }
}
