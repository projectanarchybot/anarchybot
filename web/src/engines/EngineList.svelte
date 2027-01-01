<script lang="ts">
  import { untrack } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { computerSaid } from '../lib/computer'
  import type { AccountInfo, CliEngine, EngineInfo, Settings } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineNames, makerNames, toolNames } from '../lib/texts'
  import AiRows from '../settings/AiRows.svelte'
  import EnterDialog from '../settings/EnterDialog.svelte'
  import InstallBar from '../settings/InstallBar.svelte'
  import { enterAfterInstalling, enterOnceInstalled, followInstall, progressOf, tools } from '../settings/tools.svelte'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import KeyDialog from './KeyDialog.svelte'
  import { lookForTools } from './look.svelte'
  import { offersSignIn, opensThere } from './signIn'

  /** Where connecting a first account is what the screen is for. */
  type Props = { settings: Settings }
  let { settings }: Props = $props()

  const app = useApp()
  const connecting: Record<CliEngine, Asking> = { claude: new Asking(), codex: new Asking() }
  let choosingKey = $state(false)
  const engines = $derived(settings.engines)
  const signsIn = $derived(offersSignIn(settings))
  const words = $derived(t.preparing.account)
  const computer = $derived(computerSaid(app.workspace))
  lookForTools(app)
  // Told at once that it is there, without waiting for the next look.
  followInstall(app, () => void app.change({ type: 'settings' }).catch(() => {}))

  const installs = new Asking()
  const program = $derived(tools.program)
  // One started before this page was opened is shown too. Without it, installing is still offered.
  if (untrack(() => signsIn && engines.some((one) => !one.installed))) void tools.ask(app, { type: 'tools' }).catch(() => {})

  /** The account being signed in on the page of its maker, by id. */
  let entering = $state<string>()
  const accountOf = (engine: CliEngine) => settings.accounts.find((one) => one.engine === engine && one.chosen)
  const enteringAccount = $derived(settings.accounts.find((one) => one.id === entering))

  function enter(account: AccountInfo) {
    if (!opensThere(account)) entering = account.id
    else void connecting[account.engine].run(() => app.change({ type: 'connect', engine: account.engine }))
  }
  enterOnceInstalled(() => settings, enter)

  /** One touch: what is not there yet is installed first, and the sign-in follows by itself. */
  function signIn({ engine, installed }: EngineInfo) {
    const account = accountOf(engine)
    if (!account) return
    if (installed) return enter(account)
    enterAfterInstalling(account.id)
    void installs.run(() => tools.ask(app, { type: 'installTool', id: engine }))
  }
  function stop() {
    enterAfterInstalling()
    void installs.run(() => tools.ask(app, { type: 'stopInstalling' }))
  }

  function situation({ engine, installed, account, keyEnd }: EngineInfo): string {
    // Where only keys are taken there is nothing to install by hand: a key is what it lacks.
    if (!installed) return signsIn ? t.models.notInstalled : t.models.noKey
    if (account === 'included') return t.accounts.included
    if (account === 'login') return words.signedIn
    return account === 'key' ? t.models.keyEnding(keyEnd ?? '') : signsIn ? words.enter[engine] : t.models.noKey
  }
</script>

{#if installs.failure}<Alert>{installs.failure}</Alert>{/if}
<ul class="flex flex-col gap-2.5 max-mid:gap-2">
  {#each engines as info (info.engine)}
    {const asking = $derived(connecting[info.engine])}
    {const installing = $derived(!info.installed && program?.id === info.engine ? program : undefined)}
    <PlaceRow tall title={words.names[info.engine]} detail={installing && !installing.failed ? progressOf(installing) : situation(info)}>
      {#snippet start()}<BrandMark src={markOf(info.engine)} />{/snippet}
      {#snippet end()}
        {#if info.account}
          <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
        {:else if signsIn && installing && !installing.failed}
          <Button look="quiet" class="h-11 px-4" onclick={stop}>{t.otherTools.stop}</Button>
        {:else if signsIn && !asking.busy}
          <!-- One thing is installed at a time. -->
          <Button
            class="h-11 px-4"
            aria-label={installing ? `${t.otherTools.retry}: ${toolNames[info.engine]}` : words.signInTo(words.names[info.engine])}
            disabled={!info.installed && program !== undefined && !program.failed}
            aria-busy={installs.busy}
            onclick={() => signIn(info)}
          >
            {installing ? t.otherTools.retry : words.signIn}
          </Button>
        {/if}
      {/snippet}
      {#snippet below()}
        {#if asking.busy}
          <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.models.finishLogin(computer.at)}</p>
        {/if}
        {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
        {#if installing && !installing.failed}
          <InstallBar {installing} />
        {:else if !info.installed && signsIn}
          {#if installing?.failed}<Alert>{t.otherTools.failed[installing.failed]}</Alert>{/if}
          <p class="text-13 text-muted">{t.otherTools.official(makerNames[info.engine])}</p>
        {/if}
      {/snippet}
    </PlaceRow>
  {/each}
  <AiRows {settings} tall />
  <PlaceRow tall title={words.service} detail={words.serviceNote}>
    {#snippet start()}<IconTile icon={more.key} tone="yellow" />{/snippet}
    {#snippet end()}<Button class="h-11 px-4" onclick={() => (choosingKey = true)}>{words.putKey}</Button>{/snippet}
  </PlaceRow>
</ul>
{#if choosingKey}<KeyDialog {engines} onclose={() => (choosingKey = false)} />{/if}
{#if enteringAccount}
  <EnterDialog
    id={enteringAccount.id}
    engine={enteringAccount.engine}
    name={engineNames[enteringAccount.engine]}
    onclose={() => (entering = undefined)}
  />
{/if}
