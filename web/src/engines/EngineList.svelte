<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Engine, EngineInfo, Settings } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { installCommands, toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import KeyDialog from './KeyDialog.svelte'
  import { offersSignIn } from './signIn'

  /** How often a tool still to be installed is looked for. */
  const LOOK_EVERY_MS = 5000

  /** Where connecting a first account is what the screen is for. `plain` names each by what people know. */
  type Props = { settings: Settings; plain?: boolean }
  let { settings, plain = false }: Props = $props()

  const app = useApp()
  const connecting: Record<Engine, Asking> = { claude: new Asking(), codex: new Asking() }
  let choosingKey = $state(false)
  const engines = $derived(settings.engines)
  const signsIn = $derived(offersSignIn(settings))

  // The screen moves on by itself once a tool is installed.
  const missing = $derived(engines.some((one) => !one.installed))
  $effect(() => {
    if (!missing) return
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') void app.change({ type: 'settings' }).catch(() => {})
    }, LOOK_EVERY_MS)
    return () => clearInterval(timer)
  })

  const nameOf = (engine: Engine) => (plain ? t.welcome.accounts[engine].name : toolNames[engine])

  function situation({ installed, account, keyEnd }: EngineInfo): string {
    if (!installed) return t.models.notInstalled
    if (account === 'login') return t.models.login
    return account === 'key' ? t.models.keyEnding(keyEnd ?? '') : signsIn ? t.models.signedOut : t.models.noKey
  }
</script>

<ul class="flex flex-col gap-3">
  {#each engines as info (info.engine)}
    {const asking = $derived(connecting[info.engine])}
    <li class="flex flex-col gap-2 rounded-[20px] border border-line bg-card px-4 py-4">
      <div class="flex min-h-11 items-center gap-3">
        <IconTile icon={plain ? 'sparkle' : 'squareTerminal'} tone={plain ? 'violet' : 'field'} size={44} />
        <div class="flex min-w-0 flex-1 flex-col">
          <span class="text-15 leading-5 font-semibold">{nameOf(info.engine)}</span>
          <span class={['text-muted', plain ? 'text-14' : 'text-13']}>
            {plain && !info.account && info.installed ? t.welcome.accounts[info.engine].note : situation(info)}
          </span>
        </div>
        {#if plain && info.engine === 'claude' && !info.account}<Tag>{t.welcome.recommended}</Tag>{/if}
        {#if info.account}
          <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
        {:else if signsIn && info.installed && !asking.busy}
          <Button
            class="h-9 px-3.5 max-mid:h-11"
            aria-label={t.models.connectTo(nameOf(info.engine))}
            onclick={() => void asking.run(() => app.change({ type: 'connect', engine: info.engine }))}
          >
            {t.pill.connect}
          </Button>
        {/if}
      </div>
      {#if asking.busy}
        <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.models.finishLogin}</p>
      {/if}
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      {#if !info.installed}
        <p class="text-13 text-muted">{t.models.install}</p>
        <Command command={installCommands[info.engine]} />
      {/if}
    </li>
  {/each}
</ul>
<Button look="quiet" class="h-11 self-start px-1 text-blue-ink!" onclick={() => (choosingKey = true)}>
  <span class="flex items-center gap-2"><Icon name="key" size={16} />{plain ? t.welcome.useKey : t.models.useKey}</span>
</Button>
{#if choosingKey}<KeyDialog {engines} onclose={() => (choosingKey = false)} />{/if}
