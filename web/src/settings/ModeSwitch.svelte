<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import SwitchLine from '../ui/SwitchLine.svelte'

  const app = useApp()
  const asking = new Asking()

  const set = (advanced: boolean) => void asking.run(() => app.ask({ type: 'setMode', advanced }))
</script>

<!-- Who only takes part, with no assistant to talk to yet, has nothing else to change to. -->
<SwitchLine disabled={!app.owns && !app.assistant} name={t.mode.title} help={t.mode.help} get={() => !app.simple} {set}>
  {#snippet lead()}<span class="flex text-muted"><Icon name={more.wrench} /></span>{/snippet}
</SwitchLine>
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
