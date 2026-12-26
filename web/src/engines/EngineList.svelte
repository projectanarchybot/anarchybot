<script lang="ts">
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { computerSaid } from '../lib/computer'
  import type { CliEngine, EngineInfo, Settings } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { installCommands } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import KeyDialog from './KeyDialog.svelte'
  import { lookForTools } from './look.svelte'
  import { offersSignIn } from './signIn'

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

  function situation({ engine, installed, account, keyEnd }: EngineInfo): string {
    if (!installed) return t.models.notInstalled
    if (account === 'included') return t.accounts.included
    if (account === 'login') return words.signedIn
    return account === 'key' ? t.models.keyEnding(keyEnd ?? '') : signsIn ? words.enter[engine] : t.models.noKey
  }
</script>

<ul class="flex flex-col gap-2.5 max-mid:gap-2">
  {#each engines as info (info.engine)}
    {const asking = $derived(connecting[info.engine])}
    <PlaceRow tall title={words.names[info.engine]} detail={situation(info)}>
      {#snippet start()}<BrandMark src={markOf(info.engine)} />{/snippet}
      {#snippet end()}
        {#if info.account}
          <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
        {:else if signsIn && info.installed && !asking.busy}
          <Button
            class="h-11 px-4"
            aria-label={words.signInTo(words.names[info.engine])}
            onclick={() => void asking.run(() => app.change({ type: 'connect', engine: info.engine }))}
          >
            {words.signIn}
          </Button>
        {/if}
      {/snippet}
      {#snippet below()}
        {#if asking.busy}
          <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.models.finishLogin(computer.at)}</p>
        {/if}
        {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
        {#if !info.installed}
          <p class="text-13 text-muted">{t.models.install(computer.in)}</p>
          <Command command={installCommands[info.engine]} raised />
        {/if}
      {/snippet}
    </PlaceRow>
  {/each}
  <PlaceRow tall title={words.service} detail={words.serviceNote}>
    {#snippet start()}<IconTile icon={more.key} tone="yellow" />{/snippet}
    {#snippet end()}<Button class="h-11 px-4" onclick={() => (choosingKey = true)}>{words.putKey}</Button>{/snippet}
  </PlaceRow>
</ul>
{#if choosingKey}<KeyDialog {engines} onclose={() => (choosingKey = false)} />{/if}
