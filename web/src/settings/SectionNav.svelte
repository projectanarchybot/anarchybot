<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { settingsHref, SETTINGS, type SettingsSection } from '../lib/route'
  import HelpRow from '../help/HelpRow.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { sectionLists } from './findable'
  import { sectionLooks } from './groups'
  import SettingsSearch from './SettingsSearch.svelte'

  /** The column beside a section on a wide screen: the search and the sections, the open one marked. */
  let { current }: { current: SettingsSection } = $props()

  const app = useApp()
  const words = $derived(t.settingsSections)
  const lists = $derived(sectionLists(app))
</script>

{#snippet rows(title: string, shown: SettingsSection[])}
  {#if shown.length > 0}
    <h2 class="px-3 pt-3 pb-1 text-13 font-semibold text-muted">{title}</h2>
    <ul class="flex flex-col gap-0.5">
      {#each shown as one (one)}
        <li>
          <a
            class={['flex h-10 items-center gap-2.5 rounded-2xl px-3', one === current ? 'bg-field font-semibold' : 'font-medium']}
            href={settingsHref(one)}
            aria-current={one === current ? 'page' : undefined}
          >
            <IconTile {...sectionLooks[one]} size={22} />
            <span class="min-w-0 flex-1 truncate">{words.names[one]}</span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<nav class="flex w-66 flex-none flex-col gap-0.5 overflow-y-auto rounded-[24px] surface p-3" aria-label={t.settings}>
  <a class="flex h-12 flex-none items-center px-2 text-22 font-semibold" href={SETTINGS}>{t.settings}</a>
  <!-- A size under the one of the page, so that its words fit the column. -->
  <SettingsSearch class="rounded-[14px]! bg-field px-3! text-14" />
  {@render rows(words.personal, lists.own)}
  {@render rows(words.ofServer(app.workspace?.serverName), lists.server)}
  <div class="mt-auto pt-3"><HelpRow look="line" /></div>
</nav>
