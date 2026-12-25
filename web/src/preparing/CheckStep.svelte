<script lang="ts">
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { lookForTools } from '../engines/look.svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { CliEngine } from '../lib/protocol'
  import { installCommands, toolNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Tag from '../ui/Tag.svelte'
  import Window from '../ui/Window.svelte'
  import { gigabytes, SYSTEMS, type ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const app = $derived(server.app)
  const words = $derived(t.preparing.check)
  const computer = $derived(server.computer)
  const settings = $derived(app.settings)
  // svelte-ignore state_referenced_locally
  lookForTools(server.app)

  let installing = $state<CliEngine>()
  const installed = (engine: CliEngine) => settings?.engines.some((one) => one.engine === engine && one.installed) === true
  /** With neither program nor another way to have an account, no bot could think. */
  const blocked = $derived(settings !== undefined && !settings.engines.some((one) => one.installed) && settings.providers.length === 0 && !app.workspace?.models.tools?.length)

  const about = $derived.by(() => {
    if (!computer) return t.settingsPage.loading
    const free = computer.free === undefined ? undefined : words.free(gigabytes(computer.free))
    if (narrow.current) return free ?? SYSTEMS[computer.system]
    const memory = computer.memory === undefined ? undefined : words.memory(gigabytes(computer.memory))
    return [SYSTEMS[computer.system], memory, free].filter((part) => part !== undefined).join(', ')
  })
</script>

{#snippet fine(label: string)}
  {#if narrow.current}
    <DoneMark /><span class="sr-only">{label}</span>
  {:else}
    <Tag tone="green">{label}</Tag>
  {/if}
{/snippet}

<Step
  {server}
  step={0}
  title={words.title}
  note={words.note}
  failure={blocked ? words.needsOne : undefined}
  next={{ disabled: !settings || blocked, run: () => void server.go(1) }}
>
  <ul class="flex flex-col gap-2.5 max-mid:gap-2">
    <PlaceRow tall title={narrow.current ? words.computerShort : words.computer} detail={about}>
      {#snippet start()}<IconTile icon={more.monitor} tone="green" />{/snippet}
      {#snippet end()}{#if computer}{@render fine(words.fine)}{/if}{/snippet}
    </PlaceRow>
    <PlaceRow tall title={words.internet} detail={!computer ? t.settingsPage.loading : computer.internet ? words.working : words.offline}>
      {#snippet start()}<IconTile icon="wifi" tone="blue" />{/snippet}
      {#snippet end()}{#if computer?.internet}{@render fine(words.fine)}{/if}{/snippet}
    </PlaceRow>
    {#each ['claude', 'codex'] as const as engine (engine)}
      <PlaceRow tall title={toolNames[engine]} detail={!narrow.current ? words.why[engine] : installed(engine) ? words.installed : words.whyShort[engine]}>
        {#snippet start()}<BrandMark src={markOf(engine)} />{/snippet}
        {#snippet end()}
          {#if installed(engine)}
            {@render fine(words.installed)}
          {:else if settings && computer && !computer.contained}
            <Button class="h-11 px-4" aria-label={words.installTitle(toolNames[engine])} onclick={() => (installing = engine)}>{words.install}</Button>
          {/if}
        {/snippet}
      </PlaceRow>
    {/each}
    <PlaceRow tall title={words.browser} detail={!computer ? t.settingsPage.loading : computer.browser ? words.found(computer.browser) : words.noBrowser}>
      {#snippet start()}<IconTile icon="appWindow" tone="pink" />{/snippet}
      {#snippet end()}{#if computer?.browser}{@render fine(words.fine)}{/if}{/snippet}
    </PlaceRow>
  </ul>
  {#snippet extra()}
    {#if !narrow.current}
      <Button look="quiet" class="h-12 px-4" aria-busy={server.looking.busy} onclick={() => void server.look()}>{words.again}</Button>
    {/if}
  {/snippet}
</Step>

{#if installing && !installed(installing)}
  <Window title={words.installTitle(toolNames[installing])} onclose={() => (installing = undefined)}>
    <p class="text-15 leading-[22px] text-muted">{words.installText}</p>
    <Command command={installCommands[installing]} />
    {#snippet actions()}
      <Button look="quiet" onclick={() => (installing = undefined)}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
