const escaped = (text: string): string => text.replace(/[&<>"]/g, (one) => `&#${one.charCodeAt(0)};`)

const CHAT = '<path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-5.2A8 8 0 1 1 21 12Z"/>'
const CROSS = '<path d="M18 6 6 18M6 6l12 12"/>'
/** A round button that the style of the site does not reshape. */
const ROUND = 'display:flex;align-items:center;justify-content:center;box-sizing:border-box;margin:0;padding:0;border:0;cursor:pointer'

const drawn = (size: number, path: string): string =>
  `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`

/**
 * What goes into the site of the person: a round button that opens the window of the bot above it.
 * Plain HTML, so that the site runs no script of ours and needs none of its own. It is a popover:
 * the X over the window, Escape and the focus going back to the button are then of the browser,
 * which nothing inside the frame could do to the page around it.
 */
export function siteCode(address: string, label: string, name: string, close: string): string {
  // One for each bot, so that two of them on one page do not open each other.
  const id = `anarchy-${address.slice(address.lastIndexOf('/') + 1).replace(/\W/g, '')}`
  // A browser without popovers would show the window always: there it is not shown at all.
  // The round button takes the colours of the site under it (its `color-scheme`), and the X those
  // of the window, which follows who visits.
  return `<style>
#${id}+button>svg+svg,#${id}:popover-open+button>svg{display:none}
#${id}:popover-open+button>svg+svg{display:inline}
#${id}>button{color:#101214}
@media (prefers-color-scheme:dark){#${id}>button{color:#f3f5f7}}
@supports not selector(:popover-open){#${id}{display:none}}
</style>
<div id="${id}" popover role="dialog" aria-label="${escaped(label)}" style="inset:auto 16px 84px auto;margin:0;padding:0;border:0;background:none;overflow:visible">
<button type="button" popovertarget="${id}" popovertargetaction="hide" aria-label="${escaped(close)}" style="${ROUND};position:absolute;top:12px;right:16px;width:44px;height:44px;border-radius:22px;background:none">${drawn(18, CROSS)}</button>
<iframe src="${escaped(address)}" title="${escaped(name)}" loading="lazy" style="display:block;width:min(348px,calc(100vw - 32px));height:min(424px,calc(100vh - 100px));border:0;border-radius:26px;box-shadow:0 18px 48px #00000024;color-scheme:light dark"></iframe>
</div>
<button type="button" popovertarget="${id}" aria-label="${escaped(label)}" style="${ROUND};position:fixed;right:16px;bottom:16px;z-index:2147483647;width:56px;height:56px;border-radius:28px;background:#101214;background:light-dark(#101214,#f3f5f7);color:#fff;color:light-dark(#fff,#101214)">${drawn(24, CHAT)}${drawn(24, CROSS)}</button>`
}
