//! Notices about cookies: the button that refuses is pressed when there is one. None that accepts
//! ever is.

use serde_json::Value;

use crate::{BrowserError, page::Page};

/// Whether a thing is inside a notice about cookies.
const IN_NOTICE: &str = r#"function() {
  const about = /cookie|consent|lgpd|gdpr|rgpd/i;
  const up = one => one.parentElement || one.getRootNode().host;
  for (let at = up(this), far = 0; at && far < 8; at = up(at), far++) {
    if (at === document.body || at === document.documentElement) return false;
    const named = `${at.id} ${at.getAttribute('class')} ${at.getAttribute('aria-label')}`;
    const text = at.textContent || '';
    if (about.test(named) || (text.length < 3000 && about.test(text))) return true;
  }
  return false;
}"#;

/// Presses the button that refuses, in a notice about cookies, through shadows. Only a button
/// that stays on the page is pressed, and only one whose words are these, whole.
const REFUSE: &str = r#"(() => {
  const words = new Set(['rejeitar', 'rejeitar tudo', 'rejeitar todos', 'recusar', 'recusar tudo',
    'recusar todos', 'não aceitar', 'continuar sem aceitar', 'apenas necessários',
    'somente necessários', 'só os necessários', 'apenas os necessários', 'reject', 'reject all',
    'decline', 'decline all', 'refuse', 'refuse all', 'deny', 'deny all', 'only necessary',
    'necessary only', 'essential only', 'only essential', 'continue without accepting',
    'use necessary only', 'rechazar', 'rechazar todo', 'rechazar todas', 'solo necesarias',
    'refuser', 'tout refuser', 'continuer sans accepter', 'ablehnen', 'alle ablehnen',
    'nur notwendige', 'nur erforderliche']);
  const inNotice = IN_NOTICE;
  const said = one => (one.innerText || one.value || one.getAttribute('aria-label') || '')
    .toLowerCase().replace(/\s+/g, ' ').replace(/( all| todos os| os)? cookies$/, '').trim();
  const roots = [document];
  while (roots.length) {
    for (const one of roots.shift().querySelectorAll('*')) {
      if (one.shadowRoot) roots.push(one.shadowRoot);
      const presses = one.matches('button, [role=button], input[type=button]')
        || (one.tagName === 'A' && !/^https?:/i.test(one.getAttribute('href') || ''));
      if (presses && words.has(said(one)) && one.getClientRects().length && inNotice.call(one)) {
        one.click();
        return true;
      }
    }
  }
  return false;
})()"#;

pub(crate) async fn is_in_notice(page: &Page, backend: i64) -> bool {
    let found = page.on_node(backend, IN_NOTICE, Value::Null).await;
    found.is_ok_and(|found| found == true)
}

/// Refuses what a notice of this page asks to keep, when it lets one.
pub(crate) async fn refuse(page: &Page) -> Result<(), BrowserError> {
    let script = REFUSE.replace("IN_NOTICE", IN_NOTICE);
    if page.evaluate(script).await?["value"] == true {
        page.settle().await;
    }
    Ok(())
}
