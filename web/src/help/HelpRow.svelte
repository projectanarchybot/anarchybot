<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./HelpDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { marked } from '../settings/finding.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import LinkRow from '../ui/LinkRow.svelte'

  /** In the column of the sections it is one more row of it. */
  let { compact = false }: { compact?: boolean } = $props()

  const app = useApp()
  let open = $state(false)
</script>

<!-- In the settings, where the name of the person leads. -->
<div class={['flex-none', compact ? 'rounded-2xl' : 'rounded-3xl surface']} tabindex="-1" {@attach marked('ajuda')}>
  {#if compact}
    <button type="button" class="flex h-10 w-full items-center gap-2.5 rounded-2xl px-3 text-left font-medium" onclick={() => (open = true)}>
      <IconTile icon="bookOpen" tone="blue" size={22} />
      {t.helpDesk.title}
    </button>
  {:else}
    <LinkRow onclick={() => (open = true)} icon="bookOpen" tone="blue" title={t.helpDesk.title} note={t.helpDesk.note} />
  {/if}
</div>

{#if open && app.workspace}
  {#await dialog() then { default: HelpDialog }}
    <HelpDialog workspace={app.workspace} onclose={() => (open = false)} />
  {/await}
{/if}
