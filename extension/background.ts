/**
 * Opens the panel at the touch that also gives the tab, and learns from the sites the person
 * chose: only the title and the address of what they visit there.
 */
import { learnFrom } from './learn'

chrome.action.onClicked.addListener((tab) => {
  // Within the gesture, or the browser refuses to open it.
  void chrome.sidePanel.open({ windowId: tab.windowId })
  // A panel already open looks at the tab again: it was just given.
  void chrome.runtime.sendMessage({ type: 'clicked' }).catch(() => {})
})

// The key is read by the pages of the extension alone, never by what runs in a site.
void chrome.storage.local.setAccessLevel({ accessLevel: 'TRUSTED_CONTEXTS' })

chrome.tabs.onUpdated.addListener((id, change, tab) => {
  if (change.status === 'complete' && tab.url && !tab.incognito) void learnFrom(id, tab.url, tab.title ?? '')
})
