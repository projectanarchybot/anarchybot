<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Approval } from '../lib/protocol'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import AskForm from './AskForm.svelte'
  import Credentials from './Credentials.svelte'
  import SafeNote from './SafeNote.svelte'

  let { approval }: { approval: Approval } = $props()

  const app = useApp()
  const asker = $derived(app.workspace?.requests.find((one) => one.approval.id === approval.id)?.agentId)
  let user = $state('')
  /** Lives only while the card is on the screen. */
  let password = $state('')
  let keep = $state(true)
</script>

<AskForm
  {approval}
  refuseLabel={t.adjust.notNow}
  submitLabel={t.sites.signIn}
  written={() => ({ type: 'writeSignIn', approvalId: approval.id, user, password, keep })}
>
  <Credentials bind:user bind:password />
  <SwitchLine name={t.sites.keep} get={() => keep} set={(on) => (keep = on)} />
  {#if asker}<SafeNote text={t.sites.direct(app.agent(asker).name)} />{/if}
</AskForm>
