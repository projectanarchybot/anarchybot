<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { CARRIED_MARK } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  const app = useApp()
  const asking = new Asking()
  let none = $state(false)

  /** By a link of one use, which enters as who is here. What was being written goes after the `#`, which no server is sent. */
  async function open() {
    await asking.run(async () => {
      const { url } = await app.ask({ type: 'pair' })
      if (!url?.startsWith('https:')) return void (none = true)
      const draft = app.current?.draft
      location.assign(url + location.hash + (draft ? CARRIED_MARK + encodeURIComponent(draft) : ''))
    })
  }
</script>

<!-- A browser gives the microphone only to a page with a lock. Entering by a link is for its owner. -->
{#if !window.isSecureContext && !app.workspace?.me}
  <Button class="h-11 w-full" aria-busy={asking.busy} onclick={() => void open()}>{t.voice.openSafely}</Button>
  {#if none || asking.failure}<Alert>{asking.failure ?? t.voice.noSafeWay}</Alert>{/if}
{/if}
