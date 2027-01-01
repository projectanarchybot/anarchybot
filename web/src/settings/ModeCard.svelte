<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import RowsCard from './RowsCard.svelte'

  const app = useApp()
  const asking = new Asking()

  const set = (advanced: boolean) => void asking.run(() => app.ask({ type: 'setMode', advanced }))
</script>

<RowsCard name="modo" label={t.mode.title}>
  <li class="grid items-center py-2">
    <SwitchLine largerHelp name={t.mode.title} help={narrow.current ? t.mode.helpShort : t.mode.help} get={() => app.advanced} {set} />
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </li>
</RowsCard>
