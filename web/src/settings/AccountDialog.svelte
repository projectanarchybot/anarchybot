<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { AccountInfo, CliEngine, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineOptions, installCommands, makerNames, toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import ItemDialog from './ItemDialog.svelte'
  import { tools } from './tools.svelte'

  /**
   * Without an account, adds one with `id`. `broken` is of its program, which is there and does not
   * open. `onwatch` hears that its installation began.
   */
  type Props = {
    id: string
    account: AccountInfo | undefined
    installed: boolean
    broken: boolean
    signsIn: boolean
    onenter: () => void
    onwatch: (engine: CliEngine) => void
    onclose: () => void
  }
  let { id, account, installed, broken, signsIn, onenter, onwatch, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()

  let engine = $state<CliEngine>(untrack(() => account?.engine ?? 'claude'))
  let name = $state(untrack(() => (account ? account.name || t.accounts.mainName : '')))
  /** Lives only while the dialog is open. */
  let key = $state('')

  const put = (next: string | undefined): SettingsQuestion => ({ type: 'putAccount', id, engine, name: name.trim(), key: next })

  const install = () =>
    void asking.run(async () => {
      await tools.ask(app, { type: 'installTool', id: engine })
      onwatch(engine)
    })
</script>

<ItemDialog
  title={account ? t.accounts.change : t.accounts.add}
  bind:name
  save={() => put(key.trim() || undefined)}
  removal={account && account.id !== account.engine
    ? {
        label: t.accounts.remove,
        title: t.accounts.removeTitle(account.name),
        text: t.accounts.removeText,
        question: { type: 'removeAccount', id },
      }
    : undefined}
  {onclose}
>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !account}
    <Segmented label={t.form.engine} fill options={engineOptions} bind:value={engine}>
      {#snippet lead(engine)}<BrandMark src={markOf(engine)} size={18} />{/snippet}
    </Segmented>
  {/if}
  <Field label={signsIn ? t.accounts.key : t.models.apiKey}>
    {#snippet children(field)}
      <SecretInput {field} bind:value={key} placeholder={account?.account === 'key' ? t.keepEmpty : undefined} />
    {/snippet}
  </Field>
  {#if !account}
    {#if signsIn}<p class="text-13 text-muted">{t.accounts.saveToEnter}</p>{/if}
  {:else if account.account === 'key'}
    <div class="flex items-center justify-between gap-3">
      <p class="text-13 text-muted">{t.models.keyEnding(account.keyEnd ?? '')}</p>
      <RemoveButton
        label={t.models.removeKey}
        title={t.models.removeKeyTitle}
        text={t.models.removeKeyText(computer.of)}
        onremove={() => void asking.run(() => app.change(put('')))}
      />
    </div>
  {:else if account.command !== undefined && (!installed || broken)}
    <p class="text-13 text-muted">{t.otherTools.official(makerNames[engine])}</p>
    <Button class="h-10 self-start px-4.5 max-mid:h-11" aria-busy={asking.busy} onclick={install}>
      {broken ? t.accounts.repair : t.otherTools.install}
    </Button>
  {:else if !installed}
    <p class="text-13 text-muted">{t.models.install(computer.in)}</p>
    <Command command={installCommands[account.engine]} />
  {:else if account.command !== undefined && account.account === 'login'}
    <div class="flex flex-col gap-2">
      <div class="flex gap-2">
        <Button class="h-10 flex-1 max-mid:h-11" onclick={onenter}>{t.accounts.switchAccount}</Button>
        <Button look="quiet" class="h-10 flex-1 max-mid:h-11" aria-busy={asking.busy} onclick={() => void asking.run(() => app.change({ type: 'accountLeave', id }))}>
          {t.accounts.leave}
        </Button>
      </div>
      <p class="text-13 text-muted">{t.accounts.leaveNote}</p>
    </div>
  {:else if account.command !== undefined}
    <Button class="h-10 self-start px-4.5 max-mid:h-11" onclick={onenter}>{t.otherTools.enter}</Button>
  {/if}
  {#if account && !account.chosen}
    <Button
      class="h-10 self-start px-4.5 max-mid:h-11"
      aria-label={`${t.accounts.use}: ${toolNames[account.engine]}`}
      onclick={() => void asking.run(() => app.change({ type: 'useAccount', id }))}
    >
      {t.accounts.use}
    </Button>
  {/if}
</ItemDialog>
