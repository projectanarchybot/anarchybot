<script lang="ts">
  import type { Workspace } from '../lib/protocol'
  import { BOARD } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Performance from './Performance.svelte'
  import type { Period } from './summary'

  let { workspace }: { workspace: Workspace } = $props()

  let period = $state<Period>('week')
</script>

<SectionPage app="quadro" title={t.performance.title} note={t.performance.note} back={BOARD} close>
  <Performance {workspace} bind:period />
</SectionPage>
