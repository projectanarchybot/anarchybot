<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { dayOf, list, timeOfDay, usd } from '../lib/format'
  import type { Settings } from '../lib/protocol'
  import { settingsHref, type SettingsGroup } from '../lib/route'
  import { toolNames, t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Count from '../ui/Count.svelte'
  import { groupLooks } from './groups'
  import LanguageCard from './LanguageCard.svelte'
  import ThemeCard from './ThemeCard.svelte'

  type Props = { settings: Settings; used: number; estimated: boolean | undefined }
  let { settings, used, estimated }: Props = $props()

  const connected = $derived(settings.engines.filter((one) => one.account).map((one) => toolNames[one.engine]))
  const broken = $derived(settings.connectors.filter((one) => one.error).length)

  /** What each group says of how it stands, without opening it. */
  const summaries: Record<SettingsGroup, string> = $derived({
    modelos: connected.length > 0 ? t.models.areConnected(list(connected), connected.length) : t.models.noneConnected,
    limite: settings.limitUsd === undefined ? t.form.used(usd(used, estimated)) : `${usd(used, estimated)} ${t.outOf(usd(settings.limitUsd))}`,
    conectores: broken > 0 ? t.connectors.needAttention(broken) : t.connectors.count(settings.connectors.length),
    cofre: t.vault.count(settings.secrets.length),
    backup: settings.backup.at === undefined ? t.backup.none : `${dayOf(settings.backup.at, now())}, ${timeOfDay(settings.backup.at)}`,
    acesso: t.access.count(settings.sessions.length),
  })
</script>

{#snippet group(groups: SettingsGroup[])}
  <ul class="flex flex-none flex-col rounded-3xl surface">
    {#each groups as name (name)}
      <li>
        <a href={settingsHref(name)} class="flex h-17 items-center gap-3 rounded-3xl px-3.5">
          <IconTile {...groupLooks[name]} size={38} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="text-15 font-medium">{t.settingsPage.groups[name]}</span>
            <span class="truncate text-13 text-muted">{summaries[name]}</span>
          </span>
          {#if name === 'conectores' && broken > 0}<Count value={broken} />{:else}<Icon name="chevronRight" class="text-muted" />{/if}
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

{@render group(['modelos', 'limite'])}
{@render group(['conectores', 'cofre', 'backup'])}
<ThemeCard />
<LanguageCard />
{@render group(['acesso'])}
