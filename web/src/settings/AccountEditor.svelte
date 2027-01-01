<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { CliEngine, Settings } from '../lib/protocol'
  import { offersSignIn } from '../engines/signIn'
  import AccountDialog from './AccountDialog.svelte'
  import { engineNames } from '../lib/texts'
  import EnterDialog from './EnterDialog.svelte'
  import InstallDialog from './InstallDialog.svelte'
  import { followInstall, tools } from './tools.svelte'

  /**
   * The windows of one account: `id` is of the one on the dialog, which may be one still to be made,
   * `entering` of the one being signed in, and `watched` is the program whose installation is shown.
   */
  type Props = { settings: Settings; id: string | undefined; entering?: string; watched?: CliEngine; onclose?: () => void }
  let { settings, id = $bindable(), entering = $bindable(), watched = $bindable(), onclose }: Props = $props()

  const app = useApp()
  /** The one being made, until it is shown again or given up. */
  let added: string | undefined

  const accounts = $derived(settings.accounts)
  const installed = (engine: string) => settings.engines.find((one) => one.engine === engine)?.installed ?? false
  const enteringAccount = $derived(accounts.find((one) => one.id === entering))

  $effect.pre(() => {
    if (id !== undefined && !accounts.some((one) => one.id === id)) added = id
  })

  followInstall(app)

  // What an installation changed is in the settings.
  let ran = false
  $effect(() => {
    if (tools.program) ran = true
    else if (ran) {
      ran = false
      void app.change({ type: 'settings' }).catch(() => {})
    }
  })

  /** One just made without a key is shown again, now with its way to sign in. */
  function close() {
    id = accounts.find((one) => one.id === added && !one.account && one.command)?.id
    added = undefined
    if (id === undefined) onclose?.()
  }
</script>

{#if id !== undefined}
  {#key id}
    {const account = $derived(accounts.find((one) => one.id === id))}
    <AccountDialog
      {id}
      {account}
      signsIn={offersSignIn(settings)}
      installed={account !== undefined && installed(account.engine)}
      broken={settings.engines.some((one) => one.engine === account?.engine && one.broken)}
      onenter={() => {
        entering = id
        id = undefined
      }}
      onwatch={(engine) => {
        watched = engine
        id = undefined
      }}
      onclose={close}
    />
  {/key}
{/if}
{#if enteringAccount}
  <EnterDialog
    id={enteringAccount.id}
    engine={enteringAccount.engine}
    name={engineNames[enteringAccount.engine]}
    onclose={() => {
      entering = undefined
      onclose?.()
    }}
  />
{/if}
{#if watched}
  <InstallDialog
    id={watched}
    onclose={() => {
      watched = undefined
      onclose?.()
    }}
  />
{/if}
