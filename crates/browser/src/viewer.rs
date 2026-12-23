//! The person looking at the browser of a conversation. Pictures are taken only while somebody
//! does, and the next one only once the last was received.

use std::sync::Arc;

use serde_json::json;
use tokio::sync::watch;

use crate::{
    BrowserError,
    act::site_of,
    page::{Frame, Input, Size},
    pool::Browsers,
    window::{Seen, Shown, Window},
};

struct Looked {
    shown: Shown,
    changed: watch::Receiver<()>,
    frames: watch::Receiver<Option<Arc<Frame>>>,
}

/// The person looking. Looking ends when it is dropped.
pub struct Viewer {
    window: Arc<Window>,
    /// Whether they may take it over.
    acts: bool,
    changed: watch::Receiver<()>,
    /// The page last looked at, with what it tells.
    page: Option<Looked>,
    /// What the person said they look at it in, if they did.
    size: Option<Size>,
    /// Something changed and was not told yet.
    pending: bool,
}

impl Browsers {
    /// Someone who looks, and who may take it over when `acts`.
    #[must_use]
    pub fn watch(&self, conversation: &str, acts: bool) -> Viewer {
        let window = self.window(conversation);
        window.come(acts);
        let changed = window.changed.subscribe();
        Viewer {
            window,
            acts,
            changed,
            page: None,
            size: None,
            pending: true,
        }
    }
}

async fn newer<T>(receiver: Option<&mut watch::Receiver<T>>) {
    // A page that is gone tells nothing more: the window says when there is another.
    if let Some(receiver) = receiver
        && receiver.changed().await.is_ok()
    {
        return;
    }
    std::future::pending().await
}

impl Viewer {
    /// The next thing to show. It is safe to give up waiting for it.
    pub async fn next(&mut self) -> Seen {
        loop {
            // Kept until it is told, so that giving up halfway loses nothing.
            if self.pending {
                self.follow().await;
                let view = self.window.view().await;
                self.pending = false;
                return Seen::View(Box::new(view));
            }
            let (page_changed, frames) = match &mut self.page {
                Some(looked) => (Some(&mut looked.changed), Some(&mut looked.frames)),
                None => (None, None),
            };
            tokio::select! {
                // What it is comes before what it looks like.
                biased;
                Ok(()) = self.changed.changed() => self.pending = true,
                () = newer(page_changed) => self.pending = true,
                () = newer(frames) => {
                    let frame = self.page.as_mut().and_then(|looked| {
                        looked.frames.borrow_and_update().clone()
                    });
                    if let Some(frame) = frame {
                        return Seen::Frame(frame);
                    }
                }
            }
        }
    }

    /// Takes the page the window shows now as the one looked at.
    async fn follow(&mut self) {
        let shown = self.window.shown();
        let same = match (&shown, &self.page) {
            (Some(shown), Some(before)) => Arc::ptr_eq(&shown.page, &before.shown.page),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.page = shown.map(|shown| {
            let changed = shown.page.changed.subscribe();
            let mut frames = shown.page.frames.subscribe();
            frames.mark_changed();
            Looked {
                shown,
                changed,
                frames,
            }
        });
        self.show().await;
    }

    fn shown(&self) -> Option<&Shown> {
        self.page.as_ref().map(|looked| &looked.shown)
    }

    /// The last picture was received, and the next may come.
    pub fn received(&self, frame: &Frame) {
        if let Some(shown) = self.shown() {
            shown.page.taken(frame);
        }
    }

    /// The size the person looks at it in.
    pub async fn resize(&mut self, size: Size) {
        self.size = Some(size.within_bounds());
        self.show().await;
    }

    /// Takes pictures of the page, laid out in the size of who looks when they said one.
    async fn show(&self) {
        if let Some(shown) = self.shown() {
            let (page, size) = (Arc::clone(&shown.page), self.size);
            // Apart, so that it is finished even when nobody waits for it anymore.
            let resized = tokio::spawn(async move {
                if let Some(size) = size {
                    page.resize(size).await?;
                }
                page.cast(true).await
            });
            if let Ok(Err(error)) = resized.await {
                tracing::debug!(%error, "could not show the page");
            }
        }
    }

    pub fn take_over(&self) {
        self.window.take_over();
    }

    pub fn give_back(&self) {
        self.window.give_back();
    }

    /// What the person does in the picture. Nothing unless they have taken it over. It is never
    /// kept or written down.
    ///
    /// # Errors
    ///
    /// When the browser does not take it.
    pub async fn input(&self, input: Input) -> Result<(), BrowserError> {
        match self.shown() {
            Some(shown) if self.window.is_held() => {
                shown.running.touch();
                shown.page.keep_to(None).await?;
                shown.page.input(input).await
            }
            _ => Ok(()),
        }
    }

    /// Goes where the person wrote, which takes the browser over. False when it is no web address.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn go(&self, address: &str) -> Result<bool, BrowserError> {
        let address = address.trim();
        let address = match address.contains("://") {
            true => address.to_owned(),
            false => format!("https://{address}"),
        };
        if site_of(&address).is_none() {
            return Ok(false);
        }
        if let Some(shown) = self.shown() {
            self.window.take_over();
            shown.page.keep_to(None).await?;
            // Not waited for: the pictures show it loading.
            shown.page.tell("Page.navigate", json!({"url": address}))?;
        }
        Ok(true)
    }

    /// Back is -1, forward is 1.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn travel(&self, by: i64) -> Result<(), BrowserError> {
        if let Some(shown) = self.shown() {
            self.window.take_over();
            shown.page.keep_to(None).await?;
            if let Some(entry) = shown.page.entry(by).await? {
                shown
                    .page
                    .tell("Page.navigateToHistoryEntry", json!({"entryId": entry}))?;
            }
        }
        Ok(())
    }

    /// # Errors
    ///
    /// When the browser does not answer.
    pub fn reload(&self) -> Result<(), BrowserError> {
        if let Some(shown) = self.shown() {
            self.window.take_over();
            shown.page.tell("Page.reload", json!({}))?;
        }
        Ok(())
    }

    /// The page as text, for who cannot see the picture.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn text(&self) -> Result<String, BrowserError> {
        match self.shown() {
            Some(shown) => shown.page.outline().await,
            None => Ok(String::new()),
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        if self.window.leave(self.acts) > 0 {
            return;
        }
        if let Some(shown) = self.window.shown()
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            runtime.spawn(async move {
                // Failing means the page is gone, and takes no pictures either.
                let _ = shown.page.cast(false).await;
            });
        }
    }
}
