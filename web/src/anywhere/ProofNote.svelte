<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { computerSaid } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import type { Proof } from './proof.svelte'
  import SiteButton from './SiteButton.svelte'

  /** In a window that asks whether it is the person: by the account, or the way to it. */
  let { proof }: { proof: Proof } = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
</script>

<p class="text-muted">{proof.byAccount ? t.places.proveText : t.places.noProof(computer.in)}</p>
<!-- With no account to answer by, the window has no button of its own: the site is the way on. -->
{#if !proof.byAccount}<SiteButton />{/if}
{#if proof.offline}<Alert>{t.places.accountTrouble(computer).offline}</Alert>{/if}
