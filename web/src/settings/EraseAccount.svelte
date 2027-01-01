<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { OwnState } from '../lib/protocol'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'

  /** The button that erases the account of who is on the screen, and what is asked before. */
  type Props = { look?: 'quiet'; class: string; onasked?: (state: OwnState) => void }
  let { look, class: extra, onasked }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let sure = $state(false)

  // A guest goes at once, and the server ends the tab without an answer. Anyone else is told the
  // day, and the tab starts again.
  async function erase() {
    const asked = await asking.run(async () => {
      const state = await app.ask({ type: 'eraseAccount' })
      onasked?.(state)
    })
    if (asked) sure = false
  }
</script>

<Button {look} class={extra} onclick={() => (sure = true)}>{t.account.erase}</Button>

{#if sure}
  <Ask title={t.account.sure} onclose={() => (sure = false)} accept={{ label: t.account.erase, asking, run: () => void erase() }}>
    <p class="text-muted">{app.guest ? t.account.guestErased : t.account.erased}</p>
    <p class="text-muted">{app.guest ? t.account.guestKept : t.account.kept}</p>
  </Ask>
{/if}
