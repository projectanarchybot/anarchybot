<script lang="ts">
  import type { Installation } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { percentOf } from './tools.svelte'

  /** The bar under the row of a tool being installed: full once the download came. */
  let { installing }: { installing: Installation } = $props()
</script>

<div class="h-1.5 overflow-hidden rounded-full bg-field" role="progressbar" aria-label={t.otherTools.installing(installing.name)} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percentOf(installing)}>
  <div class="h-full rounded-full bg-blue" style:width="{installing.step === 'download' ? percentOf(installing) : 100}%"></div>
</div>
