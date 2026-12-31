<script lang="ts">
  import { untrack } from 'svelte'
  import { computerSaid } from '../lib/computer'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { comingAt } from '../lib/format'
  import type { AccountInfo, CliEngine, Settings } from '../lib/protocol'
  import ToolsInDay from '../care/ToolsInDay.svelte'
  import { offersSignIn } from '../engines/signIn'
  import { modelGroups, unhidden } from '../lib/page-agents'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { engineNames, toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import AccountEditor from './AccountEditor.svelte'
  import LocalAiOffer from '../ties/LocalAiOffer.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import { tools } from './tools.svelte'

  type Props = { settings: Settings; wanted: boolean }
  let { settings, wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const connecting = new Asking()
  /** The id of the account on the dialog, which may be one still to be made. */
  let editing = $state<string>()
  /** The id of the account being signed in. */
  let entering = $state<string>()
  /** The program whose installation is on screen. */
  let watched = $state<CliEngine>()

  const accounts = $derived(settings.accounts)
  const choices = $derived(settings.choices)
  const signsIn = $derived(offersSignIn(settings))
  const program = $derived(tools.program)
  const newer = $derived(signsIn ? (tools.status?.programs ?? []).filter((one) => one.engine !== program?.id) : [])
  const several = $derived(accounts.length > new Set(accounts.map((one) => one.engine)).size)

  const groups = $derived(app.workspace ? modelGroups(app.workspace) : [])
  /** What a new bot answers with: what was chosen, or the first model of the account in use. */
  const newBot = $derived.by(() => {
    const engine = accounts.find((one) => one.chosen)?.engine ?? 'claude'
    return app.workspace?.models.newBot ?? { engine, model: app.workspace?.models[engine][0] ?? '' }
  })

  function pickForNewBots(value: string) {
    const picked = groups.flatMap((group) => group.options).find((one) => `${one.engine} ${one.model}` === value)
    if (picked) void asking.inTurn(value, () => tools.ask(app, { type: 'setNewBot', engine: picked.engine, model: picked.model }))
  }

  function titleOf({ engine, name, account }: AccountInfo): string {
    if (account === 'included') return `${engineNames[engine]}, ${t.accounts.included}`
    return name === '' ? toolNames[engine] : `${engineNames[engine]}, ${name}`
  }
  const engineOf = (engine: CliEngine) => settings.engines.find((one) => one.engine === engine)
  const installed = ({ engine }: AccountInfo) => engineOf(engine)?.installed ?? false
  /** Where the tab is on the computer of the server, the first account signs in in its browser. */
  const connectable = (one: AccountInfo) => one.window && one.chosen && !one.account && installed(one)
  /** The installation shown in the row of the account in use of its tool. */
  const installingOf = ({ engine, chosen }: AccountInfo) => (chosen && program?.id === engine ? program : undefined)
  const broken = ({ engine, chosen }: AccountInfo) => signsIn && chosen && engineOf(engine)?.broken
  const percent = () => (program?.total ? Math.floor((100 * program.done) / program.total) : 0)

  function progress({ step, failed }: NonNullable<typeof program>): string {
    if (failed) return t.otherTools.failed[failed]
    if (step === 'download') return t.accounts.downloading(percent())
    return step === 'wait' ? t.accounts.waitingBots : t.accounts.checking
  }

  function detail(one: AccountInfo): string {
    const installing = installingOf(one)
    if (installing) return progress(installing)
    if (one.resetsAt !== undefined) return t.accounts.resets(comingAt(one.resetsAt, now()))
    if (one.account === 'included') return t.accounts.includedNote
    if (one.account === 'key') return t.models.keyEnding(one.keyEnd ?? '')
    if (broken(one)) return t.accounts.broken
    if (one.account === 'login') return t.accounts.login
    if (!installed(one)) return signsIn ? t.accounts.notInstalled : t.models.notInstalled
    return signsIn ? t.accounts.signedOut : t.models.noKey
  }

  /** Installs, updates or repairs one of the two programs, and shows how it goes. */
  const install = (engine: CliEngine, type: 'installTool' | 'updateTool' = 'installTool') =>
    void asking.run(async () => {
      await tools.ask(app, { type, id: engine })
      watched = engine
    })

  const stop = () => void asking.run(() => tools.ask(app, { type: 'stopInstalling' }))

  // How the programs stand, and whether newer ones are out.
  if (untrack(() => signsIn)) void asking.run(() => tools.ask(app, { type: 'tools', look: true }))

  const use = (id: string) => void asking.inTurn(id, () => app.change({ type: 'useAccount', id }))

  const choose = (change: Partial<Settings['choices']>) =>
    void asking.inTurn(change, () => app.change({ type: 'setAccountChoices', ...choices, ...change }))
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
    <IconButton icon="plus" label={t.accounts.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (editing = newId())} />
  {/snippet}
  {#if asking.failure || connecting.failure}<Alert>{asking.failure ?? connecting.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#snippet bar()}
      <div class="h-1.5 overflow-hidden rounded-full bg-field" role="progressbar" aria-label={t.otherTools.installing(program?.name ?? '')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent()}>
        <div class="h-full rounded-full bg-blue" style:width="{program?.step === 'download' ? percent() : 100}%"></div>
      </div>
    {/snippet}
    {#each accounts as account (account.id)}
      {const installing = $derived(installingOf(account))}
      <ItemRow
        title={titleOf(account)}
        detail={detail(account)}
        below={installing && !installing.failed ? bar : undefined}
        onopen={installing ? () => (watched = account.engine) : account.account === 'included' ? undefined : () => (editing = account.id)}
      >
        {#snippet start()}<BrandMark src={markOf(account.engine)} />{/snippet}
        {#snippet end()}
          {#if installing?.failed}
            <Button class="h-9 px-3.5 max-mid:h-11" onclick={() => (watched = account.engine)}>{t.otherTools.retry}</Button>
          {:else if installing}
            <Button look="quiet" class="h-9 px-3.5 max-mid:h-11" onclick={stop}>{t.otherTools.stop}</Button>
          {:else if account.resetsAt !== undefined}
            <Tag tone="orange"><Icon name="clock" size={14} />{t.accounts.waiting}</Tag>
          {:else if broken(account)}
            <Button class="h-9 px-3.5 max-mid:h-11" onclick={() => install(account.engine)}>{t.accounts.repair}</Button>
          {:else if signsIn && account.chosen && !account.account && !installed(account)}
            <Button class="h-9 px-3.5 max-mid:h-11" onclick={() => install(account.engine)}>{t.otherTools.install}</Button>
          {:else if connectable(account) && !connecting.busy}
            <Button
              class="h-9 px-3.5 max-mid:h-11"
              aria-label={t.models.connectTo(toolNames[account.engine])}
              onclick={() => void connecting.run(() => app.change({ type: 'connect', engine: account.engine }))}
            >
              {t.pill.connect}
            </Button>
          {:else if !account.account && !connectable(account) && account.command !== undefined && installed(account)}
            <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.otherTools.enter}: ${titleOf(account)}`} onclick={() => (entering = account.id)}>
              {t.otherTools.enter}
            </Button>
          {:else if !account.account}
            <Tag>{signsIn ? t.accounts.noLogin : t.accounts.noKey}</Tag>
          {:else if account.chosen}
            <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.accounts.inUse}</Tag>
          {:else if account.account === 'included'}
            <!-- It has no dialog, where the others are put in use. -->
            <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.accounts.use}: ${titleOf(account)}`} onclick={() => use(account.id)}>
              {t.accounts.use}
            </Button>
          {:else}
            <Tag>{t.accounts.ready}</Tag>
          {/if}
        {/snippet}
      </ItemRow>
    {/each}
    {#each newer as one (one.engine)}
      <ItemRow title={toolNames[one.engine]} detail={t.accounts.newer(engineOf(one.engine)?.version ?? '', one.newer)}>
        {#snippet start()}<BrandMark src={markOf(one.engine)} />{/snippet}
        {#snippet end()}
          <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.otherTools.update}: ${toolNames[one.engine]}`} onclick={() => install(one.engine, 'updateTool')}>
            {t.otherTools.update}
          </Button>
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  {#if connecting.busy}
    <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.models.finishLogin(computer.at)}</p>
  {/if}
  {#if several}<p class="text-13 text-muted">{t.accounts.oneAtATime}</p>{/if}
  {#if app.owns}<LocalAiOffer />{/if}
  <ul class="flex flex-col gap-2 border-t border-line pt-3">
    {@render toggle(t.accounts.autoSwitch, t.accounts.autoSwitchNote, choices.autoSwitch, (autoSwitch) => choose({ autoSwitch }))}
    {@render toggle(t.accounts.autoWait, t.accounts.autoWaitNote, choices.autoWait, (autoWait) => choose({ autoWait }))}
  </ul>
  {#if app.advanced}
    <Field label={t.otherTools.newBot}>
      {#snippet children(field)}
        <Select {...field} class="w-full" value={`${newBot.engine} ${newBot.model}`} onchoose={pickForNewBots}>
          {#each unhidden(groups, app.order.models, newBot) as group (group.name)}
            {#each group.options as one (one.model)}
              <option value="{one.engine} {one.model}">{group.name}, {one.label}</option>
            {/each}
          {/each}
        </Select>
        <p class="text-13 text-muted">{t.otherTools.newBotNote}</p>
      {/snippet}
    </Field>
  {/if}
  <ToolsInDay />
</SettingsCard>

<AccountEditor {settings} bind:id={editing} bind:entering bind:watched />
