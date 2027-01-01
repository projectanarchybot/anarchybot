//! The person looking at the browser of a conversation. Pictures are taken only while somebody
//! does, and the next one only once the last was received.

use std::sync::{Arc, atomic::Ordering};

use hyper::body::Bytes;
use serde_json::json;
use tokio::sync::watch;

use crate::{
    BrowserError,
    act::{site_of, without_secrets},
    page::{Frame, Input, Size},
    pool::Browsers,
    teach::{Recording, Step},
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
    /// Who they are: what is private to another is not shown to them.
    person: String,
    /// Whether they may take it over.
    acts: bool,
    changed: watch::Receiver<()>,
    /// The page last looked at, with what it tells.
    page: Option<Looked>,
    /// What the person said they look at it in, if they did.
    size: Option<Size>,
    /// Something changed and was not told yet.
    pending: bool,
    /// What they are showing, to be repeated.
    lesson: Option<Recording>,
}

impl Browsers {
    /// Someone who looks, and who may take it over when `acts`.
    #[must_use]
    pub fn watch(&self, conversation: &str, acts: bool, person: &str) -> Viewer {
        let window = self.window(conversation);
        window.come(acts);
        let changed = window.changed.subscribe();
        Viewer {
            window,
            person: person.to_owned(),
            acts,
            changed,
            page: None,
            size: None,
            pending: true,
            lesson: None,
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
                let view = self.window.view(Some(&self.person)).await;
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
                        let newest = looked.frames.borrow_and_update();
                        // Marked while it is held: who replaces it then knows it was taken.
                        if let Some(frame) = &*newest {
                            frame.seen.store(true, Ordering::Relaxed);
                        }
                        newest.clone()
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
        let shown = shown.filter(|shown| !shown.hidden_from(&self.person));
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

    /// The page, once it was told that it is the one shown: who asks may have to be kept from it.
    fn told(&self) -> Option<&Shown> {
        self.shown().filter(|_| !self.pending)
    }

    /// The page, taken over by the person, whom no list of sites holds.
    async fn taken_over(&self) -> Result<Option<&Shown>, BrowserError> {
        let Some(shown) = self.shown() else {
            return Ok(None);
        };
        self.take_over();
        shown.page.keep_to(None).await?;
        Ok(Some(shown))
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
            let window = Arc::clone(&self.window);
            // Apart, so that it is finished even when nobody waits for it anymore.
            let resized = tokio::spawn(async move {
                if let Some(size) = size {
                    // Else who looks goes on drawing, and pointing, by the size it had.
                    if page.resize(size).await? {
                        window.tell();
                    }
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
        self.window.touched(&self.person);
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
    pub async fn input(&mut self, input: Input) -> Result<(), BrowserError> {
        let Some(looked) = &self.page else {
            return Ok(());
        };
        if !self.window.is_held() {
            return Ok(());
        }
        let shown = &looked.shown;
        shown.running.touch();
        self.window.touched(&self.person);
        if let Some(lesson) = &mut self.lesson
            && let Err(error) = lesson.before(&shown.page, &input).await
        {
            tracing::debug!(%error, "could not note what was shown");
        }
        shown.page.keep_to(None).await?;
        shown.page.input(input).await
    }

    /// Begins to note what the person does, to be repeated, which takes the browser over.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn teach(&mut self) -> Result<(), BrowserError> {
        if let Some(shown) = self.shown() {
            self.window.take_over();
            self.lesson = Some(Recording::begin(&shown.page).await?);
        }
        Ok(())
    }

    /// What was noted so far, while something is being shown.
    #[must_use]
    pub fn lesson(&self) -> Option<&[Step]> {
        self.lesson.as_ref().map(|lesson| lesson.steps.as_slice())
    }

    /// Ends the showing and gives what was noted.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn taught(&mut self) -> Result<Vec<Step>, BrowserError> {
        let Some(mut lesson) = self.lesson.take() else {
            return Ok(Vec::new());
        };
        if let Some(looked) = &self.page {
            lesson.flush(&looked.shown.page).await?;
        }
        Ok(lesson.steps)
    }

    /// The person's answer to what a replay waits a yes for.
    pub fn answer(&self, yes: bool) {
        self.window.answer(yes);
    }

    pub fn stop_replay(&self) {
        self.window.stop_replay();
    }

    /// Goes where the person wrote, which takes the browser over. False when it is no web address.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn go(&mut self, address: &str) -> Result<bool, BrowserError> {
        let address = address.trim();
        let address = match address.contains("://") {
            true => address.to_owned(),
            false => format!("https://{address}"),
        };
        if site_of(&address).is_none() {
            return Ok(false);
        }
        if let Some(lesson) = &mut self.lesson {
            let url = without_secrets(&address);
            lesson.push(Step::Open { url });
        }
        if let Some(shown) = self.taken_over().await? {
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
    pub async fn travel(&mut self, by: i64) -> Result<(), BrowserError> {
        if by < 0
            && let Some(lesson) = &mut self.lesson
        {
            lesson.push(Step::Back);
        }
        if let Some(shown) = self.taken_over().await?
            && let Some(entry) = shown.page.entry(by).await?
        {
            shown
                .page
                .tell("Page.navigateToHistoryEntry", json!({"entryId": entry}))?;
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

    /// Pictures what moves smaller, for a slow line, or as large as it is looked at.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn lighter(&self, light: bool) -> Result<(), BrowserError> {
        match self.shown() {
            Some(shown) => shown.page.lighter(light).await,
            None => Ok(()),
        }
    }

    /// One clear picture of a page that is still.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn sharp(&self) -> Result<Option<Bytes>, BrowserError> {
        match self.told() {
            Some(shown) => shown.page.sharp().await.map(Some),
            None => Ok(None),
        }
    }

    /// Another tab, which takes the browser over. False when it holds as many as it may.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn new_tab(&self) -> Result<bool, BrowserError> {
        match self.taken_over().await? {
            Some(shown) => shown.page.new_tab().await,
            None => Ok(true),
        }
    }

    /// Shows another tab, which takes the browser over.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn switch_tab(&self, tab: &str) -> Result<(), BrowserError> {
        match self.taken_over().await? {
            Some(shown) => shown.page.switch_tab(tab).await,
            None => Ok(()),
        }
    }

    /// Closes a tab, which takes the browser over.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn close_tab(&self, tab: &str) -> Result<(), BrowserError> {
        match self.taken_over().await? {
            Some(shown) => shown.page.close_tab(tab).await,
            None => Ok(()),
        }
    }

    /// What is selected in the page. Nothing unless the person has taken it over.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn copy(&self) -> Result<String, BrowserError> {
        match self.told() {
            Some(shown) if self.window.is_held() => shown.page.selection().await,
            _ => Ok(String::new()),
        }
    }

    /// The site of the page looked at.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn site(&self) -> Result<Option<String>, BrowserError> {
        match self.shown() {
            Some(shown) => Ok(site_of(&shown.page.place().await?.url)),
            None => Ok(None),
        }
    }

    /// Loads the page again, once what is fetched at its site changed.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub fn whole_changed(&self) -> Result<(), BrowserError> {
        if let Some(shown) = self.shown() {
            shown.page.whole_changed();
        }
        self.reload()
    }

    /// The page as text, for who cannot see the picture.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn text(&self) -> Result<String, BrowserError> {
        match self.told() {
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
