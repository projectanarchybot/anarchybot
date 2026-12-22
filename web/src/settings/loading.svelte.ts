import { untrack } from 'svelte'
import type { App } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import type { Workspace } from '../lib/protocol'

/** Brings the settings for a page of them, and brings them again when a sign-in ends. For the script of the page. */
export function loadSettings(app: App, workspace: () => Workspace): Asking {
  const loading = new Asking()
  // What changed in another tab since the last visit is seen too.
  void loading.run(() => app.change({ type: 'settings' }))

  // A sign-in finishes in another tab, and only the server knows.
  const before = untrack(() => workspace().connectorsRev)
  $effect(() => {
    // A refusal is already logged by the connection.
    if (workspace().connectorsRev !== before) untrack(() => void app.change({ type: 'settings' }).catch(() => {}))
  })
  return loading
}
