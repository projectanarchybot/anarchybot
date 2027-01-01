<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Settings } from '../lib/protocol'
  import { marked } from './finding.svelte'
  import TerminalSwitch from './TerminalSwitch.svelte'

  let { terminal }: { terminal: Settings['terminal'] } = $props()
</script>

<section class="card flex-none gap-2!" aria-label={t.settingsPage.groups.terminal} tabindex="-1" {@attach marked('terminal')}>
  <TerminalSwitch {terminal} />
</section>
