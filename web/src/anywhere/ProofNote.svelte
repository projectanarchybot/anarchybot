<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { computerSaid } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import type { Proof } from './proof.svelte'

  /** In place of the field of the code, in a window that asks whether it is the person. */
  let { proof }: { proof: Proof } = $props()

  const app = useApp()
</script>

<p class="text-muted">{t.places.proveText}</p>
{#if proof.offline}<Alert>{t.places.accountTrouble(computerSaid(app.workspace)).offline}</Alert>{/if}
