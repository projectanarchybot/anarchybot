//! What an app of the project calls itself: the title of its first page.

use std::{collections::BTreeMap, time::Duration};

use futures_util::future::join_all;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    time::timeout,
};

use super::connect;

/// An app that takes longer is listed without a name.
const WAIT: Duration = Duration::from_millis(700);
/// The title is at the start of a page.
const MOST_BYTES: u64 = 64 * 1024;
const MOST_APPS: usize = 8;
const LONGEST_NAME: usize = 60;

/// The names of those of `ports` whose first page has a title. Asked all at once.
pub(crate) async fn names(ports: &[u16]) -> BTreeMap<u16, String> {
    let asked = ports.iter().take(MOST_APPS).map(|&port| async move {
        let page = timeout(WAIT, first_page(port)).await.ok()??;
        Some((port, title(&page)?))
    });
    join_all(asked).await.into_iter().flatten().collect()
}

async fn first_page(port: u16) -> Option<Vec<u8>> {
    let mut stream = connect(port).await?;
    let asked = format!("GET / HTTP/1.0\r\nHost: localhost:{port}\r\nAccept: text/html\r\n\r\n");
    stream.write_all(asked.as_bytes()).await.ok()?;
    let mut page = Vec::new();
    let mut piece = [0; 4096];
    // Stops at the title: a server that keeps the connection open is not waited for.
    while (page.len() as u64) < MOST_BYTES && title(&page).is_none() {
        match stream.read(&mut piece).await {
            Ok(0) | Err(_) => break,
            Ok(read) => page.extend_from_slice(piece.get(..read)?),
        }
    }
    Some(page)
}

/// The text inside the first `<title>`, on one line.
fn title(page: &[u8]) -> Option<String> {
    let page = String::from_utf8_lossy(page);
    // Only ASCII letters change, so the places stay the same.
    let lower = page.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let from = open + lower.get(open..)?.find('>')? + 1;
    let until = from + lower.get(from..)?.find("</title")?;
    let words: Vec<_> = page.get(from..until)?.split_whitespace().collect();
    let name = words
        .join(" ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let name: String = name.chars().take(LONGEST_NAME).collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_called_by_the_title_of_its_page() {
        let page = b"HTTP/1.0 200 OK\r\n\r\n<html><head><TITLE lang=\"pt\">\n  Agenda &amp; \n contas </Title>";
        assert_eq!(title(page).as_deref(), Some("Agenda & contas"));
        assert_eq!(title(b"<title></title>"), None);
        assert_eq!(title(b"<title>cut in the mid"), None);
        assert_eq!(title(b"{\"ok\":true}"), None);
        let long = format!("<title>{}</title>", "a".repeat(200));
        assert_eq!(title(long.as_bytes()).map(|name| name.len()), Some(60));
    }
}
