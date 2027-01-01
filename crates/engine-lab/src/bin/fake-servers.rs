//! A calendar, an e-mail account and a service of the store that only pretend, for the tests of the
//! screens against the real server: says where they are, one per line, and serves until it is ended.

use std::{
    io::{Write, stdout},
    time::Duration,
};

use anyhow::Result;
use engine_lab::{FakeCalendar, FakeMail, FakeSignIn};
use jiff::{ZonedDateTime, civil::Date, tz::TimeZone};

#[tokio::main]
async fn main() -> Result<()> {
    let calendar = FakeCalendar::start().await?;
    let mut day = today();
    put_meeting(&calendar, day);
    let service = FakeSignIn::start().await?;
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
    writeln!(out, "service {}", service.address())?;
    out.flush()?;
    drop(out);
    // The tests that use it may begin on one day and end on the next.
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        if day != today() {
            day = today();
            put_meeting(&calendar, day);
        }
    }
}

fn today() -> Date {
    ZonedDateTime::now().with_time_zone(TimeZone::UTC).date()
}

fn put_meeting(calendar: &FakeCalendar, day: Date) {
    let day = day.strftime("%Y%m%d");
    calendar.put(
        "reuniao",
        &format!("UID:reuniao\nSUMMARY:Reunião\nDTSTART:{day}T150000Z\nDTEND:{day}T160000Z"),
    );
}
