//! A `StatusNotifierItem`, which KDE and most desktops show, and GNOME with an extension. Where
//! nothing shows it, it says so and waits for one that does.

use ksni::{Handle, Icon, MenuItem, ToolTip, TrayMethods as _, menu::StandardItem};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    icons,
    menu::{Pick, State, header},
    run::Said,
    words::Words,
};

struct Item {
    words: &'static Words,
    state: State,
    said: UnboundedSender<Said>,
}

impl Item {
    fn say(&self, said: Said) {
        // Failing means the program is ending.
        let _ = self.said.send(said);
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "anarchy-bot".to_owned()
    }

    fn title(&self) -> String {
        "anarchy".to_owned()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let Some((mut data, width, height)) = icons::dots(icons::of_state(self.state)) else {
            return Vec::new();
        };
        // How solid comes first here.
        for dot in data.as_chunks_mut::<4>().0 {
            dot.rotate_right(1);
        }
        let (Ok(width), Ok(height)) = (i32::try_from(width), i32::try_from(height)) else {
            return Vec::new();
        };
        vec![Icon {
            width,
            height,
            data,
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: header(self.words, self.state),
            ..ToolTip::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        self.say(Said::Picked(Pick::Open));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let top = StandardItem {
            label: header(self.words, self.state),
            enabled: false,
            ..StandardItem::default()
        };
        let mut menu = vec![top.into(), MenuItem::Separator];
        menu.extend(Pick::ALL.map(|pick| {
            StandardItem {
                label: pick.label(self.words).to_owned(),
                icon_data: icons::of_pick(pick).to_vec(),
                enabled: pick.enabled(self.state),
                activate: Box::new(move |item: &mut Self, _token| item.say(Said::Picked(pick))),
                ..StandardItem::default()
            }
            .into()
        }));
        menu
    }

    fn tray_available(&self) {
        self.say(Said::Shown(true));
    }

    fn tray_unavailable(&self, _reason: ksni::Error) -> bool {
        self.say(Said::Shown(false));
        // Kept: a panel may start after it.
        true
    }
}

pub(crate) struct Tray {
    words: &'static Words,
    said: UnboundedSender<Said>,
    item: Option<Handle<Item>>,
}

impl Tray {
    pub(crate) fn new(words: &'static Words, said: UnboundedSender<Said>) -> Self {
        Self {
            words,
            said,
            item: None,
        }
    }

    pub(crate) async fn show(&mut self, state: Option<State>) {
        let Some(state) = state else {
            if let Some(item) = self.item.take() {
                item.shutdown().await;
            }
            return;
        };
        if let Some(item) = &self.item {
            item.update(|item| item.state = state).await;
            return;
        }
        let item = Item {
            words: self.words,
            state,
            said: self.said.clone(),
        };
        match item.assume_sni_available(true).spawn().await {
            Ok(item) => self.item = Some(item),
            Err(error) => {
                tracing::warn!(%error, "no icon by the clock");
                let _ = self.said.send(Said::Shown(false));
            }
        }
    }
}
