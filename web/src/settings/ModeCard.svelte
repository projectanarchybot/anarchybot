<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { marked } from './finding.svelte'

  const app = useApp()
  const asking = new Asking()

  const set = (advanced: boolean) => void asking.run(() => app.ask({ type: 'setMode', advanced }))
</script>

<section class="card gap-2!" tabindex="-1" {@attach marked('modo')}>
  <SwitchLine name={t.mode.title} help={t.mode.help} get={() => app.advanced} {set} />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</section>
