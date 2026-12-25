<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { AccountLimit } from '../lib/protocol'
  import { isPaid } from './limits'

  type Props = { account: AccountLimit }
  let { account }: Props = $props()
</script>

<!-- One paid by use has no window to tell of. -->
{#if !isPaid(account)}
  <p class="text-13 text-muted">{account.state === 'signedOut' ? t.limits.signInToSee : t.limits.nothingKnown}</p>
{/if}
