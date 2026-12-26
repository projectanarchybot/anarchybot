<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'
  import { takeWaiting } from './returning'

  /** Back from the site: what it gave is handed to the server, and the person is where they were. */
  let { kind, value }: { kind: 'joined' | 'confirmed'; value: string } = $props()

  const app = useApp()
  const asking = new Asking()
  // Taken before anything is asked, so that loading the page again asks nothing.
  const waiting = takeWaiting()

  const leave = () => location.replace(waiting.from || '#/')
  /** The server took the grant, and the account is its own once the service says so. */
  let joining = $state(false)

  $effect(() => {
    if (joining && app.workspace?.anywhere?.joined) leave()
  })

  async function finish() {
    const done = await asking.run(async () => {
      const { command } = waiting
      if (kind === 'joined') await app.ask({ type: 'joinedAccount', grant: value })
      // The browser takes it from there: the answer is a file, and the page stays.
      else if (command?.type === 'export') location.assign(await app.ask({ ...command, code: value }))
      else if (command) await app.ask({ ...command, code: value })
    })
    if (!done) return
    if (kind === 'joined') joining = true
    else leave()
  }

  onMount(() => void finish())
</script>

{#if asking.failure}
  <Window title={t.places.notDone} onclose={leave} onsubmit={leave}>
    <Alert>{asking.failure}</Alert>
    {#snippet actions()}
      <Button look="quiet" onclick={leave}>{t.close}</Button>
    {/snippet}
  </Window>
{:else if joining}
  <!-- Without internet this may take long: closing it leaves the server trying. -->
  <Window title={t.places.entering} onclose={leave} onsubmit={leave}>
    <Spinner label={t.places.entering} />
    {#snippet actions()}
      <Button look="quiet" onclick={leave}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
