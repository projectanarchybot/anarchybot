<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Engine, EngineInfo } from '../lib/protocol'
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

  /** How often a tool still to be installed is looked for. */
  const LOOK_EVERY_MS = 5000

  /** `boxed` gives each tool a box of its own, where connecting one is what the screen is for. */
  type Props = { engines: EngineInfo[]; boxed?: boolean }
  let { engines, boxed = false }: Props = $props()

  const app = useApp()
  const connecting: Record<Engine, Asking> = { claude: new Asking(), codex: new Asking() }
  let choosingKey = $state(false)

  // The screen moves on by itself once a tool is installed.
  const missing = $derived(engines.some((one) => !one.installed))
  $effect(() => {
    if (!missing) return
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') void app.change({ type: 'settings' }).catch(() => {})
    }, LOOK_EVERY_MS)
    return () => clearInterval(timer)
  })

  function situation({ installed, account, keyEnd }: EngineInfo): string {
    if (!installed) return t.models.notInstalled
    if (account === 'login') return t.models.login
    return account === 'key' ? t.models.keyEnding(keyEnd ?? '') : t.models.signedOut
  }
</script>

<ul class={['flex flex-col', boxed ? 'gap-3' : 'gap-2']}>
  {#each engines as info (info.engine)}
    {const asking = $derived(connecting[info.engine])}
    <li class={['flex flex-col gap-2', boxed && 'rounded-[20px] border border-line bg-card px-4 py-4']}>
      <div class="flex min-h-11 items-center gap-3">
        {#if boxed}<IconTile icon="squareTerminal" tone="field" size={44} />{/if}
        <div class="flex min-w-0 flex-1 flex-col">
          <span class={['leading-5', boxed ? 'text-15 font-semibold' : 'font-medium']}>{toolNames[info.engine]}</span>
          <span class={boxed ? 'text-13 text-muted' : 'text-12 text-muted'}>{situation(info)}</span>
        </div>
        {#if info.account}
          <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
        {:else if info.installed && !asking.busy}
          <Button
            class="h-9 px-3.5 max-mid:h-11"
            aria-label={t.models.connectTo(toolNames[info.engine])}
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
<Button
  look={boxed ? 'quiet' : 'outline'}
  class={boxed ? 'h-11 self-start px-1 text-blue-ink!' : 'h-10 w-full px-4.5 max-mid:h-11'}
  onclick={() => (choosingKey = true)}
>
  {#if boxed}
    <span class="flex items-center gap-2"><Icon name="key" size={16} />{t.models.useKey}</span>
  {:else}
    {t.models.addAccount}
  {/if}
</Button>
{#if choosingKey}<KeyDialog {engines} onclose={() => (choosingKey = false)} />{/if}
