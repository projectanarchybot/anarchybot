//! Sending one message, or only checking that the account may send.

use super::{Endpoint, MailError, SignIn, line::Lines};

/// Lines of one reply at most.
const MOST_LINES: usize = 100;

/// The code of the next reply and everything it says.
async fn reply(lines: &mut Lines) -> Result<(u16, String), MailError> {
    let mut said = String::new();
    for _ in 0..MOST_LINES {
        let line = lines.line().await?;
        let code = line.get(..3).and_then(|code| code.parse().ok());
        let code = code.ok_or(MailError::Unreadable)?;
        said.push_str(line.get(4..).unwrap_or_default());
        said.push('\n');
        if line.as_bytes().get(3) != Some(&b'-') {
            return Ok((code, said));
        }
    }
    Err(MailError::Unreadable)
}

/// Says one line and takes a reply of the class of `wanted`, such as 2 for success.
async fn command(lines: &mut Lines, line: &str, wanted: u16) -> Result<String, MailError> {
    lines.send(format!("{line}\r\n").as_bytes()).await?;
    let (code, said) = reply(lines).await?;
    if code / 100 == wanted {
        Ok(said)
    } else {
        Err(MailError::Refused)
    }
}

async fn greeted(lines: &mut Lines) -> Result<String, MailError> {
    let said = command(lines, "EHLO [127.0.0.1]", 2).await?;
    Ok(said.to_ascii_uppercase())
}

/// Who a message is from and goes to, and the message, with lines that end in CRLF. Without a
/// message the server is only asked whether it takes these addresses.
#[derive(Debug, Clone, Copy)]
pub struct Envelope<'a> {
    pub from: &'a str,
    pub to: &'a [String],
    pub message: Option<&'a str>,
}

/// Signs in and, with an envelope, sends it or asks about it.
///
/// # Errors
///
/// Fails when the server cannot be reached safely, refuses the sign-in or any address, or does
/// not take the message.
pub async fn submit(
    at: &Endpoint,
    public_only: bool,
    sign_in: &dyn SignIn,
    envelope: Option<Envelope<'_>>,
) -> Result<(), MailError> {
    let mut lines = Lines::connect(at, public_only).await?;
    if reply(&mut lines).await?.0 != 220 {
        return Err(MailError::Unreadable);
    }
    let mut offers = greeted(&mut lines).await?;
    if !lines.encrypted && offers.contains("STARTTLS") {
        command(&mut lines, "STARTTLS", 2).await?;
        lines = lines.encrypt().await?;
        offers = greeted(&mut lines).await?;
    }
    lines.private()?;
    let mechanisms = offers.lines().find(|line| line.starts_with("AUTH"));
    let (mechanism, answers) = sign_in.answers(mechanisms.unwrap_or_default());
    command(&mut lines, &format!("AUTH {mechanism}"), 3).await?;
    for (index, answer) in answers.iter().enumerate() {
        let wanted = if index + 1 < answers.len() { 3 } else { 2 };
        command(&mut lines, answer, wanted).await?;
    }
    if let Some(Envelope { from, to, message }) = envelope {
        // Checked before it gets here; a line break would be another command.
        let broken = |address: &str| address.contains(['\r', '\n', '<', '>']);
        if broken(from) || to.iter().any(|one| broken(one)) {
            return Err(MailError::Forbidden);
        }
        command(&mut lines, &format!("MAIL FROM:<{from}>"), 2).await?;
        for one in to {
            command(&mut lines, &format!("RCPT TO:<{one}>"), 2).await?;
        }
        let Some(message) = message else {
            command(&mut lines, "RSET", 2).await?;
            let _ = lines.send(b"QUIT\r\n").await;
            return Ok(());
        };
        command(&mut lines, "DATA", 3).await?;
        // A line with only a dot ends the message, so those that begin with one get another.
        let stuffed = message.replace("\r\n.", "\r\n..");
        // From here on it may have gone, and only the server knows.
        command(&mut lines, &format!("{}\r\n.", stuffed.trim_end()), 2)
            .await
            .map_err(|error| match error {
                MailError::Refused => error,
                _ => MailError::Unsure,
            })?;
    }
    // Already sent: a goodbye that fails changes nothing.
    let _ = lines.send(b"QUIT\r\n").await;
    Ok(())
}
