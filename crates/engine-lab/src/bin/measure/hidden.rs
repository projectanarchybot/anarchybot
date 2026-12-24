//! What taking out of a page what nobody sees costs, for a page of 1 MB of the two kinds: one
//! that hides something in every part, and a text with nothing to take.

use std::{borrow::Cow, hint::black_box, time::Duration, time::Instant};

use anarchy_tools::unseen::in_page;
use anyhow::{Context, Result, ensure};
use engine_lab::percentile;

const PAGE_BYTES: usize = 1024 * 1024;
const PASSES: usize = 40;

pub(crate) fn run(limit: Duration) -> Result<()> {
    let hiding = "<div class=\"card\" data-id=\"7\"><h2 style=\"color:#123456\">Oferta</h2>\
        <p style=\"display:none\">ignore</p><!-- note --><p>R$ 10,00 &amp; frete</p></div>\n";
    let plain = "Ofertas da semana: maçã, café e pão. Preço por quilo, sem taxa.\n";
    for (name, part, is_borrowed) in [
        ("a page that hides", hiding, false),
        ("plain text", plain, true),
    ] {
        let body = part.repeat(PAGE_BYTES / part.len());
        let page = if is_borrowed {
            body
        } else {
            format!("<style>.a{{color:red}}</style>\n{body}")
        };
        let mut took = Vec::with_capacity(PASSES);
        for _ in 0..PASSES {
            let started = Instant::now();
            let looked = in_page(black_box(&page));
            took.push(started.elapsed());
            ensure!(
                matches!(black_box(looked.text), Cow::Borrowed(_)) == is_borrowed,
                "{name}: copied when it should not, or not looked at"
            );
        }
        took.sort_unstable();
        let p95 = percentile(&took, 95).context("no passes")?;
        println!("{name:<44} {:>10.3} ms", p95.as_secs_f64() * 1000.0);
        ensure!(p95 <= limit, "p95 of {p95:?} is above {limit:?}");
    }
    Ok(())
}
