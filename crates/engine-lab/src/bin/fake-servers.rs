//! A calendar and an e-mail account that only pretend, for the tests of the screen against the
//! real server: says where they are, one per line, and serves until it is ended.

use std::{
    future::pending,
    io::{Write, stdout},
};

use anyhow::Result;
use engine_lab::{FakeCalendar, FakeMail};
use jiff::{ZonedDateTime, tz::TimeZone};

#[tokio::main]
async fn main() -> Result<()> {
    let today = ZonedDateTime::now().with_time_zone(TimeZone::UTC).date();
    let day = today.strftime("%Y%m%d");
    let calendar = FakeCalendar::start().await?;
    calendar.put(
        "reuniao",
        &format!("UID:reuniao\nSUMMARY:Reunião\nDTSTART:{day}T150000Z\nDTEND:{day}T160000Z"),
    );
    let mail = FakeMail::start().await?;
    mail.arrives(&format!(
        "From: Rita <rita@example.com>\nTo: {}\nSubject: Domingo\n\
         Message-ID: <domingo@example.com>\n\nVem almoçar?",
        FakeMail::USER
    ));

    let mut out = stdout().lock();
    writeln!(out, "calendar {}", calendar.account_address())?;
    writeln!(out, "imap {}", mail.imap_port)?;
    writeln!(out, "smtp {}", mail.smtp_port)?;
    out.flush()?;
    drop(out);
    pending().await
}
