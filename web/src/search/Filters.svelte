<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import { hangFrom } from '../ui/hang'
  import Icon from '../ui/Icon.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { KINDS, PERIODS, type Narrowing } from './filters'

  /** Each narrows the search by one touch. */
  let { narrowing = $bindable() }: { narrowing: Narrowing } = $props()

  const app = useApp()
  const bots = $derived(choosable(app.workspace?.agents ?? []))

  /** The choices of one filter, the first of them taking it away. */
  function choices<K extends 'who' | 'when' | 'kind'>(key: K, any: string, options: [NonNullable<Narrowing[K]>, string][]) {
    return [[undefined, any] as const, ...options].map(([value, name]) => ({
      name,
      checked: narrowing[key] === value,
      chosen: () => (narrowing = { ...narrowing, [key]: value }),
    }))
  }

  const menus = $derived([
    {
      label: t.search.who,
      said: narrowing.who === 'me' ? t.you : bots.find((bot) => bot.id === narrowing.who)?.name,
      items: choices('who', t.search.anyone, [['me', t.you], ...bots.map((bot): [string, string] => [bot.id, bot.name])]),
    },
    {
      label: t.search.when,
      said: narrowing.when && t.search.since[narrowing.when],
      items: choices('when', t.search.anytime, (Object.keys(PERIODS) as (keyof typeof PERIODS)[]).map((one) => [one, t.search.since[one]])),
    },
    {
      label: t.search.kind,
      said: narrowing.kind && t.search.kinds[narrowing.kind],
      items: choices('kind', t.search.anyKind, KINDS.map((one) => [one, t.search.kinds[one]])),
    },
  ])

  const chip = (on: boolean) => [
    'flex h-9 flex-none items-center gap-1.5 rounded-full px-3.5 font-medium max-mid:h-11',
    on ? 'bg-strong text-on-strong' : 'border border-line',
  ]
</script>

<div class="flex flex-none flex-wrap gap-2 px-1.5 max-mid:px-0" role="group" aria-label={t.search.filters}>
  {#each menus as menu (menu.label)}
    <RowMenu label={menu.label} items={menu.items} place={hangFrom}>
      {#snippet trigger(id)}
        <button type="button" class={chip(menu.said !== undefined)} popovertarget={id}>
          {#if menu.said !== undefined}<span class="sr-only">{menu.label}: </span>{/if}{menu.said ?? menu.label}
          <Icon name="chevronDown" size={15} />
        </button>
      {/snippet}
    </RowMenu>
  {/each}
  {#each ['favourites', 'files'] as const as key (key)}
    <button type="button" class={chip(narrowing[key] === true)} aria-pressed={narrowing[key] === true} onclick={() => (narrowing = { ...narrowing, [key]: narrowing[key] ? undefined : true })}>
      {t.search[key]}
    </button>
  {/each}
</div>
