<script lang="ts">
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { narrow } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { NoticeWay } from '../lib/protocol'
  import { GeneralSettings } from '../settings/general/general.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import BotsFolderDialog from './BotsFolderDialog.svelte'
  import ComputerSwitch from './ComputerSwitch.svelte'
  import type { ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const app = $derived(server.app)
  const words = $derived(t.preparing.care)
  const upkeep = $derived(server.upkeep)
  const settings = $derived(app.settings)
  const general = new GeneralSettings()
  const program = $derived(general.now?.program)
  const map = $derived(general.now?.map)
  const asking = new Asking()
  let choosing = $state(false)

  /** Where the person is told: this browser, and the chats that are connected. */
  const ways = $derived<NoticeWay[]>(
    settings
      ? [
          'push',
          ...(settings.notices.bot ? (['telegram'] as const) : []),
          ...(settings.notices.number ? (['whatsapp'] as const) : []),
          ...(settings.notices.slackBot ? (['slack'] as const) : []),
          ...(settings.notices.discordBot ? (['discord'] as const) : []),
        ]
      : [],
  )
  const telling = $derived(ways.some((way) => settings?.notices[way].routines))

  const tell = (on: boolean) =>
    void asking.inTurn(['tell', on], async () => {
      for (const way of ways) await app.change({ type: 'setNotices', way, kinds: { ...app.settings!.notices[way], routines: on } })
    })
  const keepCopies = (on: boolean) => void asking.inTurn(['keep', on], () => app.change({ type: 'setDailyBackup', on }))

  const said = (row: { name: string; help: string; short: string; shortHelp: string }) =>
    narrow.current ? { title: row.short, detail: row.shortHelp } : { title: row.name, detail: row.help }
</script>

<Step {server} step={4} title={words.title} note={words.note} failure={asking.failure ?? general.asking.failure} next={{ label: words.finish, run: () => void server.go(5) }}>
  <ul class="flex flex-col gap-2.5 max-mid:gap-2">
    {#if upkeep && upkeep.autostart !== undefined}
      <PlaceRow tall {...said(words.start)}>
        {#snippet start()}<IconTile icon="play" tone="green" />{/snippet}
        {#snippet end()}<ComputerSwitch of="computer" {upkeep} label={words.start.name} onchange={(kept) => (server.upkeep = kept)} />{/snippet}
      </PlaceRow>
    {/if}
    {#if settings}
      <PlaceRow tall {...said(words.copy)}>
        {#snippet start()}<IconTile icon={more.archive} tone="blue" />{/snippet}
        {#snippet end()}<Switch aria-label={words.copy.name} bind:checked={() => settings.backup.daily, keepCopies} />{/snippet}
      </PlaceRow>
    {/if}
    {#if program && !program.contained}
      <PlaceRow tall title={t.general.selfUpdate} detail={narrow.current ? words.update.shortHelp : t.general.selfUpdateHelp}>
        {#snippet start()}<IconTile icon={more.refresh} tone="violet" />{/snippet}
        {#snippet end()}<Switch aria-label={t.general.selfUpdate} bind:checked={() => program.selfUpdate, (on) => void general.change({ type: 'setSelfUpdate', on })} />{/snippet}
      </PlaceRow>
    {/if}
    {#if settings}
      <PlaceRow tall {...said(words.notify)}>
        {#snippet start()}<IconTile icon="bell" tone="orange" />{/snippet}
        {#snippet end()}<Switch aria-label={words.notify.name} bind:checked={() => telling, tell} />{/snippet}
      </PlaceRow>
    {/if}
    {#if upkeep}
      <PlaceRow tall title={words.folder} detail={narrow.current ? upkeep.folder : words.folderHelp(upkeep.folder)}>
        {#snippet start()}<IconTile icon="folder" tone="yellow" />{/snippet}
        {#snippet end()}<Button class="h-11 px-4" onclick={() => (choosing = true)}>{words.change}</Button>{/snippet}
      </PlaceRow>
    {/if}
    {#if map}
      <PlaceRow tall title={t.usageMap.name} detail={t.usageMap.help}>
        {#snippet start()}<IconTile icon="globe" tone="pink" />{/snippet}
        {#snippet end()}<Switch aria-label={t.usageMap.name} bind:checked={() => map.on, (on) => void general.change({ type: 'setUsageMap', on })} />{/snippet}
      </PlaceRow>
    {/if}
  </ul>
</Step>

{#if choosing && upkeep}
  <BotsFolderDialog folder={upkeep.folder} onclose={() => (choosing = false)} onchange={(kept) => (server.upkeep = kept)} />
{/if}
