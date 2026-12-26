const escaped = (text: string): string => text.replace(/[&<>"]/g, (one) => `&#${one.charCodeAt(0)};`)

/**
 * What goes into the site of the person: a round button that opens the window of the bot above it.
 * Plain HTML, so that the site runs no script of ours and needs none of its own.
 */
export function siteCode(address: string, label: string, name: string): string {
  return `<details style="position:fixed;right:16px;bottom:16px;z-index:2147483647">
<summary aria-label="${escaped(label)}" style="list-style:none;display:flex;align-items:center;justify-content:center;width:56px;height:56px;margin-left:auto;border-radius:28px;background:#101214;color:#fff;cursor:pointer"><svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-5.2A8 8 0 1 1 21 12Z"/></svg></summary>
<iframe src="${escaped(address)}" title="${escaped(name)}" loading="lazy" style="position:absolute;right:0;bottom:68px;width:min(348px,calc(100vw - 32px));height:min(424px,calc(100vh - 100px));border:0;border-radius:26px;box-shadow:0 18px 48px #00000024"></iframe>
</details>`
}
