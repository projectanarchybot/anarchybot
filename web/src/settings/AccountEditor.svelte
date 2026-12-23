<script lang="ts">
  import type { Settings } from '../lib/protocol'
  import { offersSignIn } from '../engines/signIn'
  import AccountDialog from './AccountDialog.svelte'

  /** `id` is of the account on the dialog, which may be one still to be made. Without one, nothing is open. */
  type Props = { settings: Settings; id: string | undefined; onclose?: () => void }
  let { settings, id = $bindable(), onclose }: Props = $props()

  /** The one being made, until it is shown again or given up. */
  let added: string | undefined

  const accounts = $derived(settings.accounts)
  const installed = (engine: string) => settings.engines.find((one) => one.engine === engine)?.installed ?? false

  $effect.pre(() => {
    if (id !== undefined && !accounts.some((one) => one.id === id)) added = id
  })

  /** One just made without a key is shown again, now with its command to sign in. */
  function close() {
    id = accounts.find((one) => one.id === added && !one.account && one.command)?.id
    added = undefined
    if (id === undefined) onclose?.()
  }
</script>

{#if id !== undefined}
  {#key id}
    {const account = $derived(accounts.find((one) => one.id === id))}
    <AccountDialog {id} {account} signsIn={offersSignIn(settings)} installed={account !== undefined && installed(account.engine)} onclose={close} />
  {/key}
{/if}
