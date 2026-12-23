//! How many questions a piece of work made to the database, for the log of what took long.

use std::{cell::Cell, future::Future};

tokio::task_local! {
    static ASKED: Cell<u32>;
}

/// Does `work`, and says how many times it read or wrote while at it.
pub async fn counting<T>(work: impl Future<Output = T>) -> (T, u32) {
    ASKED
        .scope(Cell::new(0), async {
            let done = work.await;
            (done, ASKED.with(Cell::get))
        })
        .await
}

pub(crate) fn note() {
    // Outside `counting`, nobody wants to know.
    let _ = ASKED.try_with(|asked| asked.set(asked.get() + 1));
}
