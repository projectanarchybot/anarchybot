//! A conversation is read to be written out a page at a time, however long it is.

use super::*;

impl Fixture {
    /// Reads the whole conversation as it is written out: how many messages, and the most of them
    /// and of their text that were ever held at once.
    async fn written_out(&self) -> Result<(usize, usize, usize)> {
        let id = self.conversation.id.clone();
        let (mut after, mut read, mut most, mut most_bytes) = (0, 0, 0, 0);
        loop {
            let page = self
                .store
                .written(id.clone(), PersonId::owner(), after)
                .await?;
            let Some(last) = page.last() else {
                return Ok((read, most, most_bytes));
            };
            after = last.seq;
            read += page.len();
            most = most.max(page.len());
            most_bytes = most_bytes.max(page.iter().map(|one| one.text.len()).sum());
        }
    }
}

#[tokio::test]
async fn five_thousand_messages_are_never_held_at_once() -> Result<()> {
    let fixture = Fixture::new().await?;
    for number in 2..=5_000 {
        let text = format!("recado {number}");
        fixture.send(&text, &fixture.nina).await?;
    }
    let (read, most, _) = fixture.written_out().await?;
    assert_eq!(read, 5_000);
    assert_eq!(most, 200);
    Ok(())
}

#[tokio::test]
async fn long_messages_end_a_page_before_it_is_full() -> Result<()> {
    let fixture = Fixture::new().await?;
    let long = "palavra ".repeat(5_000);
    for _ in 0..6 {
        fixture.send(&long, &fixture.nina).await?;
    }
    let (read, _, most_bytes) = fixture.written_out().await?;
    assert_eq!(read, 7);
    // Two of them pass the 64 KiB after which a page ends.
    assert!(most_bytes < 3 * long.len(), "{most_bytes}");
    Ok(())
}
