<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./HelpDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { marked } from '../settings/finding.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import LinkRow from '../ui/LinkRow.svelte'

  /**
   * Under the sections on the way in, one more line at the foot of their column, or on a phone a
   * button beside the title.
   */
  let { look }: { look: 'card' | 'line' | 'button' } = $props()

  const app = useApp()
  let open = $state(false)
</script>

<!-- In the settings, where the name of the person leads. -->
<div class={['flex-none', look === 'card' ? 'rounded-3xl surface p-2' : 'rounded-2xl']} tabindex="-1" {@attach marked('ajuda')}>
  {#if look === 'card'}
    <LinkRow entry onclick={() => (open = true)} icon="bookOpen" tone="blue" title={t.helpDesk.title} note={t.helpDesk.note} />
  {:else if look === 'line'}
    <button type="button" class="flex h-10 w-full items-center gap-2.5 rounded-2xl px-3 text-left font-medium" onclick={() => (open = true)}>
      <IconTile icon="bookOpen" tone="blue" size={22} />
      {t.helpDesk.title}
    </button>
  {:else}
    <IconButton icon="bookOpen" label={t.helpDesk.title} size={44} iconSize={22} onclick={() => (open = true)} />
  {/if}
</div>

{#if open && app.workspace}
  {#await dialog() then { default: HelpDialog }}
    <HelpDialog workspace={app.workspace} onclose={() => (open = false)} />
  {/await}
{/if}
