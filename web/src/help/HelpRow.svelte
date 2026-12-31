<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./HelpDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { marked } from '../settings/finding.svelte'
  import LinkRow from '../ui/LinkRow.svelte'

  const app = useApp()
  let open = $state(false)
</script>

<!-- In the settings, where the name of the person leads. -->
<div class="flex-none rounded-3xl surface" tabindex="-1" {@attach marked('ajuda')}>
  <LinkRow onclick={() => (open = true)} icon="bookOpen" tone="blue" title={t.helpDesk.title} note={t.helpDesk.note} />
</div>

{#if open && app.workspace}
  {#await dialog() then { default: HelpDialog }}
    <HelpDialog workspace={app.workspace} onclose={() => (open = false)} />
  {/await}
{/if}
