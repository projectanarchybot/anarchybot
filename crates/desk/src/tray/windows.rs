//! The icon of the notification area. Windows talks to it through the messages of the thread that
//! made it, so it lives on a thread of its own that runs them.

use std::sync::Arc;

use tokio::sync::mpsc::{self, UnboundedSender};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{self, IconMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::{
    icons,
    menu::{Pick, State, header},
    run::Said,
    words::Words,
};

pub(crate) struct Tray {
    shown: UnboundedSender<Option<State>>,
}

impl Tray {
    pub(crate) fn new(words: &'static Words, said: UnboundedSender<Said>) -> Self {
        let (shown, mut states) = mpsc::unbounded_channel::<Option<State>>();
        let (clicked, drawn) = (said.clone(), said.clone());
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                // Failing means the program is ending, here and below.
                let _ = clicked.send(Said::Picked(Pick::Open));
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let picked = Pick::ALL.into_iter().find(|pick| event.id.0 == id(*pick));
            if let Some(pick) = picked {
                let _ = said.send(Said::Picked(pick));
            }
        })));
        std::thread::spawn(move || {
            winmsg_executor::block_on(async move {
                let (mut icon, mut shown) = (None, true);
                while let Some(state) = states.recv().await {
                    let done = draw(&mut icon, words, state);
                    if let Err(error) = &done {
                        tracing::warn!(%error, "no icon by the clock");
                    }
                    // Only a change is news: what hears it draws again.
                    if done.is_ok() != shown {
                        shown = done.is_ok();
                        let _ = drawn.send(Said::Shown(shown));
                    }
                }
            });
        });
        Self { shown }
    }

    // Async as on Linux, where it waits for the desktop.
    #[allow(clippy::unused_async)]
    pub(crate) async fn show(&mut self, state: Option<State>) {
        // Failing means the thread of the icon is gone, which it said why.
        let _ = self.shown.send(state);
    }
}

fn id(pick: Pick) -> String {
    (pick as u8).to_string()
}

fn draw(
    icon: &mut Option<TrayIcon>,
    words: &Words,
    state: Option<State>,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(state) = state else {
        *icon = None;
        return Ok(());
    };
    let (dots, width, height) = icons::dots(icons::of_state(state)).ok_or("a broken picture")?;
    let picture = Icon::from_rgba(dots, width, height)?;
    let tip = header(words, state);
    let menu = Box::new(rows(words, state)?);
    if let Some(icon) = icon {
        icon.set_icon(Some(picture))?;
        icon.set_tooltip(Some(tip))?;
        icon.set_menu(Some(menu));
    } else {
        let made = TrayIconBuilder::new()
            .with_icon(picture)
            .with_tooltip(tip)
            .with_menu(menu)
            .with_menu_on_left_click(false)
            .build()?;
        *icon = Some(made);
    }
    Ok(())
}

fn rows(words: &Words, state: State) -> Result<Menu, Box<dyn std::error::Error>> {
    let menu = Menu::new();
    menu.append(&MenuItem::new(header(words, state), false, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    for pick in Pick::ALL {
        let (dots, width, height) = icons::dots(icons::of_pick(pick)).ok_or("a broken picture")?;
        let picture = menu::Icon::from_rgba(dots, width, height)?;
        menu.append(&IconMenuItem::with_id(
            id(pick),
            pick.label(words),
            pick.enabled(state),
            Some(picture),
            None,
        ))?;
    }
    Ok(menu)
}
