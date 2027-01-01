//! What of an open page nobody sees, told from how the browser laid it out and painted it, never
//! from a script of the page. The accessible tree already leaves out what is not displayed; this
//! is what is displayed and still cannot be seen.

use std::collections::{HashMap, HashSet};

use anarchy_tools::unseen::reads_on;
use serde_json::{Value, json};

/// The styles asked of every laid out node, in the order they are read.
pub(crate) const STYLES: [&str; 17] = [
    "opacity",
    "visibility",
    "font-size",
    "-webkit-text-fill-color",
    "overflow",
    "clip",
    "clip-path",
    "left",
    "top",
    "margin-left",
    "text-indent",
    "background-image",
    "transition-property",
    "transition-duration",
    "background-color",
    "position",
    "-webkit-text-security",
];
/// Further than this from its place, in pixels, a thing is off the page.
const FAR: f64 = -900.0;
/// Below this a page is not looked at yet, where what fades in when reached is still clear.
const FIRST_SCREEN: f64 = 700.0;

/// What is asked of the browser.
pub(crate) fn asked() -> Value {
    json!({"computedStyles": STYLES, "includeBlendedBackgroundColors": true})
}

/// What is so of a node and of everything inside it.
#[derive(Debug, Clone, Copy, Default)]
struct Around {
    gone: bool,
    /// Something behind the text is a picture, which shows through letters that are clear.
    pictured: bool,
    /// The colour painted by what holds the text, when nothing was moved from its place since:
    /// what is moved may lie over something else.
    behind: Option<[u8; 3]>,
}

/// One document of the snapshot, the pieces of it read here.
struct Document<'a> {
    strings: &'a [Value],
    parents: &'a [Value],
    backends: &'a [Value],
    /// For each node laid out, its place in the layout.
    laid: HashMap<usize, usize>,
    layout: &'a Value,
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|one| usize::try_from(one).ok())
}

impl<'a> Document<'a> {
    fn read(document: &'a Value, strings: &'a [Value]) -> Self {
        let layout = &document["layout"];
        let laid = list(&layout["nodeIndex"])
            .iter()
            .enumerate()
            .filter_map(|(at, node)| Some((index(node)?, at)))
            .collect();
        Self {
            strings,
            parents: list(&document["nodes"]["parentIndex"]),
            backends: list(&document["nodes"]["backendNodeId"]),
            laid,
            layout,
        }
    }

    fn text(&self, at: &Value) -> &'a str {
        let found = index(at).and_then(|at| self.strings.get(at));
        found.and_then(Value::as_str).unwrap_or_default()
    }

    fn style(&self, place: usize, name: &str) -> &'a str {
        let at = STYLES.iter().position(|one| *one == name);
        at.map_or("", |at| self.text(&self.layout["styles"][place][at]))
    }

    /// Left, top, width and height.
    fn bounds(&self, place: usize) -> [f64; 4] {
        let bounds = &self.layout["bounds"][place];
        [0, 1, 2, 3].map(|at| bounds[at].as_f64().unwrap_or_default())
    }

    /// Whether the browser told the styles of a node, as it may not for one that is only text.
    fn is_styled(&self, place: usize) -> bool {
        !list(&self.layout["styles"][place]).is_empty()
    }

    /// What this node and its styles add to what holds it.
    fn around(&self, place: usize, mut around: Around) -> Around {
        if !self.is_styled(place) {
            return around;
        }
        let [_, top, width, height] = self.bounds(place);
        let number = |name| {
            let value: &str = self.style(place, name);
            value.trim_end_matches("px").parse::<f64>().ok()
        };
        let clear = number("opacity").is_some_and(|opacity| opacity < 0.05);
        // What fades in when it is scrolled to has not been reached yet.
        let fades = matches!(self.style(place, "transition-property"), "all" | "opacity")
            || self.style(place, "transition-property").contains("opacity");
        let waits = fades && self.style(place, "transition-duration") != "0s" && top > FIRST_SCREEN;
        let cut = self.style(place, "clip").replace([' ', ','], "");
        let path = self.style(place, "clip-path");
        around.gone |= (clear && !waits)
            || (self.style(place, "overflow") != "visible" && (width <= 1.0 || height <= 1.0))
            || cut.starts_with("rect(0px0px0px0px")
            || cut.starts_with("rect(1px1px1px1px")
            || path.starts_with("inset(50%")
            || path.starts_with("inset(100%")
            || ["left", "top", "margin-left", "text-indent"]
                .into_iter()
                .any(|name| number(name).is_some_and(|far| far <= FAR));
        around.pictured |= !matches!(self.style(place, "background-image"), "" | "none");
        if !matches!(self.style(place, "position"), "" | "static") {
            around.behind = None;
        }
        let own = colour(self.style(place, "background-color"));
        if let Some(own) = own.filter(|own| own.alpha > 0.95) {
            around.behind = Some(own.rgb);
        }
        around
    }

    /// The colour the browser found behind a node, which it tells of an element more often than
    /// of the text in it.
    fn blended(&self, place: usize) -> Option<Colour> {
        colour(self.text(&self.layout["blendedBackgroundColors"][place]))
    }

    /// Whether the text laid out at `place` cannot be read, painted as `painted` says and held by
    /// the node laid out at `holder`.
    fn unreadable(
        &self,
        place: usize,
        painted: usize,
        holder: Option<usize>,
        around: Around,
    ) -> bool {
        let [left, top, width, height] = self.bounds(place);
        let size = self.style(painted, "font-size").trim_end_matches("px");
        let fill = colour(self.style(painted, "-webkit-text-fill-color"));
        let told = self.blended(painted);
        let told = told.or_else(|| holder.and_then(|holder| self.blended(holder)));
        let behind = told
            .map(|told| told.rgb)
            .or_else(|| around.behind.filter(|_| !around.pictured));
        width <= 1.0
            || height <= 1.0
            || (left + width <= FAR || top + height <= FAR)
            || size.parse::<f64>().is_ok_and(|size| size <= 1.0)
            || matches!(self.style(painted, "visibility"), "hidden" | "collapse")
            || fill.is_some_and(|fill| {
                (fill.alpha < 0.05 && !around.pictured)
                    || behind.is_some_and(|behind| !reads_on(fill.rgb, behind))
            })
    }
}

/// The nodes of a snapshot that hide what is in them, as a field of password does.
pub(crate) fn masked(snapshot: &Value) -> HashSet<i64> {
    let strings = list(&snapshot["strings"]);
    let mut found = HashSet::new();
    for document in list(&snapshot["documents"]) {
        let page = Document::read(document, strings);
        for (&node, &place) in &page.laid {
            let masked = page.is_styled(place)
                && !matches!(page.style(place, "-webkit-text-security"), "" | "none");
            if masked {
                found.extend(page.backends.get(node).and_then(Value::as_i64));
            }
        }
    }
    found
}

#[derive(Debug)]
struct Colour {
    rgb: [u8; 3],
    alpha: f64,
}

/// As the browser writes one: `rgb(…)` or `rgba(…)`.
fn colour(written: &str) -> Option<Colour> {
    let inside = written.split_once('(')?.1.strip_suffix(')')?;
    let mut parts = inside
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok());
    let mut rgb = [0; 3];
    for one in &mut rgb {
        *one = parts.next()??.clamp(0.0, 255.0) as u8;
    }
    let alpha = parts.next().flatten().unwrap_or(1.0);
    Some(Colour { rgb, alpha })
}

/// The nodes of a snapshot, as `DOMSnapshot.captureSnapshot` answers, that nobody sees: the texts
/// that cannot be read and whatever is inside something clear, clipped away or off the page.
pub(crate) fn unseen(snapshot: &Value) -> HashSet<i64> {
    let strings = list(&snapshot["strings"]);
    let documents = list(&snapshot["documents"]);
    let mut found = HashSet::new();
    // Whether the frame that holds each document is itself unseen.
    let mut hidden_frames = vec![false; documents.len()];
    for (number, document) in documents.iter().enumerate() {
        let frames = &document["nodes"]["contentDocumentIndex"];
        let frames: HashMap<usize, usize> = list(&frames["index"])
            .iter()
            .zip(list(&frames["value"]))
            .filter_map(|(node, inside)| Some((index(node)?, index(inside)?)))
            .collect();
        let page = Document::read(document, strings);
        let mut around: Vec<Around> = Vec::with_capacity(page.parents.len());
        // A node is always listed after the one that holds it.
        for (node, parent) in page.parents.iter().enumerate() {
            let mut here = index(parent)
                .and_then(|parent| around.get(parent).copied())
                .unwrap_or(Around {
                    gone: hidden_frames[number],
                    ..Around::default()
                });
            let place = page.laid.get(&node).copied();
            if let Some(place) = place {
                here = page.around(place, here);
            }
            around.push(here);
            let holder = index(parent).and_then(|parent| page.laid.get(&parent).copied());
            let unreadable = place.is_some_and(|place| {
                let painted = holder.filter(|_| !page.is_styled(place)).unwrap_or(place);
                !page.text(&page.layout["text"][place]).is_empty()
                    && page.unreadable(place, painted, holder, here)
            });
            if here.gone || unreadable {
                found.extend(page.backends.get(node).and_then(Value::as_i64));
            }
            if let Some(inside) = frames.get(&node)
                && let Some(hidden) = hidden_frames.get_mut(*inside)
            {
                *hidden = here.gone;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page of one element with a text in it, the element styled and the text as given.
    fn page(element: &[(&str, &str)], text: &[(&str, &str)], bounds: [f64; 4]) -> Value {
        let mut strings = vec![json!(""), json!("hello")];
        let mut styles = |wanted: &[(&str, &str)]| {
            let usual = |name: &str| match name {
                "visibility" | "overflow" => "visible",
                "position" => "static",
                "font-size" => "16px",
                "-webkit-text-fill-color" => "rgb(0, 0, 0)",
                _ => "",
            };
            STYLES
                .map(|name| {
                    let given = wanted.iter().find(|(one, _)| *one == name);
                    strings.push(json!(
                        given.map_or_else(|| usual(name), |&(_, value)| value)
                    ));
                    strings.len() - 1
                })
                .to_vec()
        };
        let (element, inside) = (styles(element), styles(text));
        let behind = strings.len();
        strings.push(json!("rgb(255, 255, 255)"));
        json!({"strings": strings, "documents": [{
            "nodes": {"parentIndex": [-1, 0], "backendNodeId": [10, 11]},
            "layout": {
                "nodeIndex": [0, 1],
                "styles": [element, inside],
                "bounds": [bounds, bounds],
                "text": [0, 1],
                "blendedBackgroundColors": [behind, behind],
            },
        }]})
    }

    /// Catches a password asked in a field of text taken for one anybody may type in.
    #[test]
    fn what_hides_itself_is_told() {
        const HERE: [f64; 4] = [10.0, 10.0, 200.0, 20.0];
        let hidden = page(&[("-webkit-text-security", "disc")], &[], HERE);
        assert!(masked(&hidden).contains(&10));
        for shown in ["none", ""] {
            let shown = page(&[("-webkit-text-security", shown)], &[], HERE);
            assert!(masked(&shown).is_empty());
        }
    }

    #[test]
    fn what_cannot_be_read_is_told_from_what_can() {
        const HERE: [f64; 4] = [10.0, 10.0, 200.0, 20.0];
        let seen: HashSet<i64> = HashSet::new();
        for (element, text, bounds, hidden) in [
            (&[][..], &[][..], HERE, false),
            (&[("opacity", "0")][..], &[][..], HERE, true),
            (
                &[
                    ("opacity", "0"),
                    ("transition-property", "opacity"),
                    ("transition-duration", "1s"),
                ][..],
                &[][..],
                [10.0, 2000.0, 200.0, 20.0],
                false,
            ),
            (&[][..], &[("font-size", "0px")][..], HERE, true),
            (&[][..], &[("visibility", "hidden")][..], HERE, true),
            (
                &[][..],
                &[("-webkit-text-fill-color", "rgb(254, 254, 254)")][..],
                HERE,
                true,
            ),
            (
                &[][..],
                &[("-webkit-text-fill-color", "rgba(0, 0, 0, 0)")][..],
                HERE,
                true,
            ),
            (
                &[("background-image", "linear-gradient(red, blue)")][..],
                &[("-webkit-text-fill-color", "rgba(0, 0, 0, 0)")][..],
                HERE,
                false,
            ),
            (
                &[][..],
                &[("-webkit-text-fill-color", "rgb(150, 150, 150)")][..],
                HERE,
                false,
            ),
            (&[("left", "-9999px")][..], &[][..], HERE, true),
            (&[][..], &[][..], [-9999.0, 10.0, 200.0, 20.0], true),
            // Scrolled a little above the top, as the start of a long list is.
            (&[][..], &[][..], [10.0, -300.0, 200.0, 20.0], false),
            (
                &[("clip", "rect(0px, 0px, 0px, 0px)")][..],
                &[][..],
                HERE,
                true,
            ),
            (
                &[("overflow", "hidden")][..],
                &[][..],
                [10.0, 10.0, 1.0, 1.0],
                true,
            ),
        ] {
            let found = unseen(&page(element, text, bounds));
            assert_eq!(
                found.contains(&11),
                hidden,
                "{element:?} {text:?} {bounds:?}"
            );
            assert!(hidden || found == seen, "{element:?} {text:?}");
        }
    }
}
