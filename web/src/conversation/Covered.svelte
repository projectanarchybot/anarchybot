<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'

  let { conversationId, messageId }: { conversationId: string; messageId: string } = $props()

  const app = useApp()
  const asking = new Asking()
  /** Only while it is being looked at: nothing keeps it. */
  let values = $state.raw<string[]>()

  function toggle() {
    if (values) return (values = undefined)
    void asking.run(async () => (values = await app.ask({ type: 'uncover', conversationId, messageId })))
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if values}
  <ul class="flex flex-col gap-1">
    {#each values as value, place (place)}
      <li class="flex items-center gap-2 rounded-[14px] bg-field py-1 pr-1 pl-3">
        <code class="min-w-0 flex-1 font-mono text-13 [overflow-wrap:anywhere]">{value}</code>
        <CopyButton text={value} />
      </li>
    {:else}
      <li class="text-13 text-muted">{t.covered.none}</li>
    {/each}
  </ul>
{/if}
<div>
  <Button look="quiet" class="h-11 px-2" aria-expanded={values !== undefined} inert={asking.busy} onclick={toggle}>{values ? t.covered.hide : t.covered.show}</Button>
</div>
