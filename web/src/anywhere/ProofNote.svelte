<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { computerSaid } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import type { Proof } from './proof.svelte'

  /** In a window that asks whether it is the person: by the account, or how to have one to answer with. */
  let { proof }: { proof: Proof } = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
</script>

<p class="text-muted">{proof.byAccount ? t.places.proveText : t.places.noProof(computer.in)}</p>
{#if proof.offline}<Alert>{t.places.accountTrouble(computer).offline}</Alert>{/if}
