<script lang="ts">
  import { onMount } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { list, timeOfDay, usd } from '../lib/format'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Offering, Settings } from '../lib/protocol'
  import { settingsHref, type SettingsSection } from '../lib/route'
  import { toolNames } from '../lib/texts'
  import HelpRow from '../help/HelpRow.svelte'
  import Face from '../ui/Face.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import { chatNames } from './chats'
  import { sectionLists } from './findable'
  import { newer, type GeneralSettings } from './general/general.svelte'
  import { connectorsStand, sectionLooks, showsGroup, TIMES } from './groups'

  /** The way into the settings: each section with how it stands, the person's own before the server's. */
  type Props = { settings: Settings; used: number; estimated: boolean | undefined; general: GeneralSettings }
  let { settings, used, estimated, general }: Props = $props()

  const app = useApp()
  const words = $derived(t.settingsSections)
  const lists = $derived(sectionLists(app))
  const face = $derived(app.faceOf())
  const server = $derived(app.workspace?.serverName)
  let offering = $state.raw<Offering>()

  // Only what the server answers is said; until then the row tells what the section is about.
  onMount(() => {
    if (app.participates && app.assistantId) void app.ask({ type: 'offering' }).then((answer) => (offering = answer), () => {})
  })

  const connected = $derived(settings.engines.filter((one) => one.account).map((one) => toolNames[one.engine]))
  const broken = $derived(showsGroup(app, 'conectores') ? connectorsStand(settings.connectors).broken : 0)

  const providers = $derived.by(() => {
    const said = connected.length > 0 ? t.models.areConnected(list(connected), connected.length) : t.models.noneConnected
    const limit = settings.limitUsd === undefined ? t.form.used(usd(used, estimated)) : `${usd(used, estimated)} ${t.outOf(usd(settings.limitUsd))}`
    return app.owns ? `${said}. ${limit}` : said
  })

  const notices = $derived(
    settings.notices.bot?.tied
      ? t.notices.onTelegram
      : settings.notices.number?.tied
        ? t.notices.onWhatsapp
        : settings.notices.slackBot?.tied || settings.notices.discordBot?.tied
          ? t.notices.onApp(settings.notices.slackBot?.tied ? chatNames.slack : chatNames.discord)
          : settings.notices.subscribed
            ? t.notices.onBrowser
            : t.notices.off,
  )

  const backup = $derived(
    settings.backup.at === undefined ? t.backup.none : `${t.settingsPage.groups.backup}: ${dayOf(settings.backup.at, now())}, ${timeOfDay(settings.backup.at)}`,
  )

  const notes: Record<SettingsSection, string> = $derived({
    perfil: words.notes.perfil,
    aparencia: words.notes.aparencia,
    avisos: notices,
    sugestoes: offering?.on ? `${t.offering[offering.reach]}. ${t.offering.howMany(TIMES[offering.reach])}` : words.notes.sugestoes,
    permissoes: words.notes.permissoes,
    // What the vault holds is said where the person keeps a key in it.
    dados: showsGroup(app, 'cofre') && settings.secrets.length > 0 ? t.vault.count(settings.secrets.length) : words.notes.dados,
    dispositivos: t.access.count(settings.sessions.length),
    provedores: providers,
    bots: words.notes.bots,
    pessoas: app.manages ? t.people.note : t.divides.title,
    servidor: [server, app.owns ? backup : undefined].filter(Boolean).join('. '),
  })

  const fresh = $derived(app.owns && general.now?.program ? newer(general.now.program) : undefined)
</script>

{#snippet rows(title: string, shown: SettingsSection[])}
  {#if shown.length > 0}
    <section class="flex min-w-0 flex-col gap-1.5" aria-label={title}>
      <h2 class="px-3 text-13 font-semibold text-muted">{title}</h2>
      <ul class="flex flex-col rounded-3xl surface p-1">
        {#each shown as one (one)}
          <li>
            <LinkRow
              href={settingsHref(one)}
              {...sectionLooks[one]}
              title={words.names[one]}
              note={notes[one]}
              wrap
              count={one === 'provedores' ? broken : 0}
              tag={one === 'servidor' && fresh ? words.newVersion : undefined}
              lead={one === 'perfil' && face?.name ? me : undefined}
            />
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

{#snippet me()}
  <Face name={face?.name ?? ''} color={face?.color} src={face && app.faceAddress(face)} size={38} />
{/snippet}

<div class={['grid items-start gap-4', !narrow.current && 'grid-cols-2']}>
  {@render rows(words.personal, lists.own)}
  <div class="flex min-w-0 flex-col gap-4">
    {@render rows(words.ofServer(server), lists.server)}
    <HelpRow />
  </div>
</div>
