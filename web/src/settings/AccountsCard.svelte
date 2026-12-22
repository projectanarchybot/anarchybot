<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { comingAt } from '../lib/format'
  import type { AccountInfo, Settings } from '../lib/protocol'
  import { offersSignIn } from '../engines/signIn'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { engineNames, toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import AccountDialog from './AccountDialog.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { settings: Settings; wanted: boolean }
  let { settings, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const connecting = new Asking()
  /** The id of the account on the dialog, which may be one still to be made. */
  let editing = $state<string>()
  let added: string | undefined

  const accounts = $derived(settings.accounts)
  const choices = $derived(settings.choices)
  const signsIn = $derived(offersSignIn(settings))
  const several = $derived(accounts.length > new Set(accounts.map((one) => one.engine)).size)

  const titleOf = ({ engine, name }: AccountInfo) => (name === '' ? toolNames[engine] : `${engineNames[engine]}, ${name}`)
  const installed = ({ engine }: AccountInfo) => settings.engines.find((one) => one.engine === engine)?.installed ?? false
  /** The first account signs in by itself, in the browser of the computer of the server. */
  const connectable = (one: AccountInfo) => signsIn && one.chosen && !one.account && one.id === one.engine && installed(one)

  function detail(one: AccountInfo): string {
    if (one.resetsAt !== undefined) return t.accounts.resets(comingAt(one.resetsAt, now()))
    if (one.account === 'key') return t.models.keyEnding(one.keyEnd ?? '')
    if (one.account === 'login') return one.id === one.engine ? t.models.login : t.accounts.ownLogin
    return installed(one) ? (signsIn ? t.models.signedOut : t.models.noKey) : t.models.notInstalled
  }

  function add() {
    added = newId()
    editing = added
  }

  /** One just made without a key is shown again, now with its command to sign in. */
  function close() {
    editing = accounts.find((one) => one.id === added && !one.account && one.command)?.id
    added = undefined
  }

  const choose = (change: Partial<Settings['choices']>) =>
    void asking.run(() => app.change({ type: 'setAccountChoices', ...choices, ...change }))
</script>

{#snippet toggle(title: string, note: string, checked: boolean, turn: (on: boolean) => void)}
  <ItemRow {title} detail={note}>
    {#snippet end()}
      <Switch aria-label={title} bind:checked={() => checked, turn} />
    {/snippet}
  </ItemRow>
{/snippet}

<SettingsCard group="modelos" {wanted}>
  {#snippet action()}
    <IconButton icon="plus" label={t.accounts.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={add} />
  {/snippet}
  {#if asking.failure || connecting.failure}<Alert>{asking.failure ?? connecting.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each accounts as account (account.id)}
      <ItemRow title={titleOf(account)} detail={detail(account)} onopen={() => (editing = account.id)}>
        {#snippet end()}
          {#if account.resetsAt !== undefined}
            <Tag tone="orange"><Icon name="clock" size={14} />{t.accounts.waiting}</Tag>
          {:else if connectable(account) && !connecting.busy}
            <Button
              class="h-9 px-3.5 max-mid:h-11"
              aria-label={t.models.connectTo(toolNames[account.engine])}
              onclick={() => void connecting.run(() => app.change({ type: 'connect', engine: account.engine }))}
            >
              {t.pill.connect}
            </Button>
          {:else if !account.account}
            <Tag>{signsIn ? t.accounts.noLogin : t.accounts.noKey}</Tag>
          {:else if account.chosen}
            <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.accounts.inUse}</Tag>
          {:else}
            <Tag>{t.accounts.ready}</Tag>
          {/if}
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  {#if connecting.busy}
    <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.models.finishLogin}</p>
  {/if}
  {#if several}<p class="text-13 text-muted">{t.accounts.oneAtATime}</p>{/if}
  <ul class="flex flex-col gap-2 border-t border-line pt-3">
    {@render toggle(t.accounts.autoSwitch, t.accounts.autoSwitchNote, choices.autoSwitch, (autoSwitch) => choose({ autoSwitch }))}
    {@render toggle(t.accounts.autoWait, t.accounts.autoWaitNote, choices.autoWait, (autoWait) => choose({ autoWait }))}
  </ul>
</SettingsCard>

{#if editing !== undefined}
  {#key editing}
    {const account = $derived(accounts.find((one) => one.id === editing))}
    <AccountDialog id={editing} {account} {signsIn} installed={account !== undefined && installed(account)} onclose={close} />
  {/key}
{/if}
