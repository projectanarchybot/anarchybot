<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** `name` is linked only at the computer of the server: said so, with a notice to take along. */
  let { name }: { name: string } = $props()

  const app = useApp()
  const asking = new Asking()
  let told = $state(false)

  const tell = () =>
    void asking.run(async () => {
      await app.ask({ type: 'askAtTheComputer', name })
      told = true
    })
</script>

<div class="flex flex-col gap-3">
  <p>{t.connectors.atTheComputer}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if told}
    <p class="text-13 text-muted" role="status">{t.connectors.told}</p>
  {:else}
    <Button class="h-11 self-start px-4.5" disabled={asking.busy} onclick={tell}>{t.connectors.tellComputer}</Button>
  {/if}
</div>
