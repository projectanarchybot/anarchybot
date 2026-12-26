<script lang="ts">
  import type { Snippet } from 'svelte'
  import CheckupCard from '../care/CheckupCard.svelte'
  import { now } from '../lib/clock.svelte'
  import { list, timeOfDay, usd } from '../lib/format'
  import { dayOf } from '../lib/page-format'
  import type { Settings } from '../lib/protocol'
  import { settingsHref, type SettingsGroup } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { toolNames } from '../lib/texts'
  import { useApp } from '../lib/app.svelte'
  import DeedsCard from '../deeds/DeedsCard.svelte'
  import HelpRow from '../help/HelpRow.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import BackgroundCard from './BackgroundCard.svelte'
  import { chatNames } from './chats'
  import { ADVANCED_GROUPS, connectorsStand, groupLooks, hasGroup } from './groups'
  import LanguageCard from './LanguageCard.svelte'
  import LeavingCard from './LeavingCard.svelte'
  import RulesCard from './RulesCard.svelte'
  import ThemeCard from './ThemeCard.svelte'
  import VoiceCard from './VoiceCard.svelte'

  /** `general`: the cards of the general settings, read whole on the screen of a phone. */
  type Props = { settings: Settings; used: number; estimated: boolean | undefined; general: Snippet }
  let { settings, used, estimated, general }: Props = $props()

  const app = useApp()

  const connected = $derived(settings.engines.filter((one) => one.account).map((one) => toolNames[one.engine]))
  const connectors = $derived(connectorsStand(settings.connectors))

  /** What each group says of how it stands, without opening it. */
  const summaries: Record<SettingsGroup, string> = $derived({
    modelos: connected.length > 0 ? t.models.areConnected(list(connected), connected.length) : t.models.noneConnected,
    servicos: t.services.count(settings.providers.length),
    ferramentas: t.otherTools.count((app.workspace?.models.tools ?? []).length),
    limite: settings.limitUsd === undefined ? t.form.used(usd(used, estimated)) : `${usd(used, estimated)} ${t.outOf(usd(settings.limitUsd))}`,
    avisos: settings.notices.bot?.tied
      ? t.notices.onTelegram
      : settings.notices.number?.tied
        ? t.notices.onWhatsapp
        : settings.notices.slackBot?.tied || settings.notices.discordBot?.tied
          ? t.notices.onApp(settings.notices.slackBot?.tied ? chatNames.slack : chatNames.discord)
          : settings.notices.subscribed
          ? t.notices.onBrowser
          : t.notices.off,
    conectores: connectors.note,
    cofre: t.vault.count(settings.secrets.length),
    senhas: t.sites.listNote,
    dados: t.sites.dataNote,
    backup: settings.backup.at === undefined ? t.backup.none : `${dayOf(settings.backup.at, now())}, ${timeOfDay(settings.backup.at)}`,
    pessoas: app.manages ? t.people.note : t.divides.title,
    acesso: t.access.count(settings.sessions.length),
    confianca: t.standing.note,
    lugar: t.places.note,
  })
</script>

{#snippet group(all: SettingsGroup[])}
  {const groups = $derived(all.filter((name) => hasGroup(app, name) && (app.advanced || !ADVANCED_GROUPS.includes(name))))}
  <ul class="flex flex-none flex-col rounded-3xl surface empty:hidden">
    {#each groups as name (name)}
      <li>
        <LinkRow
          href={settingsHref(name)}
          {...groupLooks[name]}
          title={t.settingsPage.groups[name]}
          note={summaries[name]}
          count={name === 'conectores' ? connectors.broken : 0}
        />
      </li>
    {/each}
  </ul>
{/snippet}

{@render group(['modelos', 'servicos', 'ferramentas', 'limite', 'avisos'])}
{@render group(['conectores', 'cofre', 'senhas', 'dados', 'backup'])}
{#if !app.owns && app.participates}<LeavingCard />{/if}
<ThemeCard />
<BackgroundCard />
<LanguageCard />
<VoiceCard />
{@render general()}
<RulesCard />
<DeedsCard />
{@render group(['pessoas', 'acesso', 'confianca', 'lugar'])}
<HelpRow />
{#if app.owns}<CheckupCard />{/if}
