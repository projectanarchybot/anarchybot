<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import LinkRow from '../ui/LinkRow.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import { addressOf, findCards, noteOf, sectionOf, titleOf } from './findable'
  import { sought, type Findable } from './finding.svelte'
  import { groupLooks, type CardName, type Look } from './groups'
  import { installing } from './installing.svelte'

  /** The words searched are told to who shows other things while there are none. */
  type Props = { typed?: string; class?: string }
  let { typed = $bindable(''), class: extra }: Props = $props()

  const app = useApp()
  $effect(() => installing.look())
  // No result leads to a card that is not on the screen.
  const found = $derived(findCards(app, typed).filter((name) => name !== 'instalar' || installing.card))

  // The ones that have no card of a group to take their look from.
  const OWN: Record<Exclude<Findable, CardName>, Look> = {
    voce: { icon: 'users', tone: 'blue' },
    ausente: { icon: 'calendarClock', tone: 'violet' },
    modo: { icon: 'users', tone: 'violet' },
    regras: groupLooks.acesso,
    feitos: groupLooks.antigas,
    ajuda: { icon: 'bookOpen', tone: 'blue' },
    jeito: { icon: 'house', tone: 'blue' },
  }
  /** The section a result is in, and for what is on the way in itself, what it says of itself. */
  const whereOf = (name: Findable) => {
    const section = sectionOf(name, app)
    return section ? t.settingsSections.names[section] : noteOf(name, app)
  }
  const lookOf = (name: Findable): Look => (name in OWN ? OWN[name as keyof typeof OWN] : groupLooks[name as CardName])

  function go(name: Findable) {
    typed = ''
    sought.name = name
    location.hash = addressOf(name, app)
  }
</script>

<div class="flex flex-none flex-col gap-2">
  <SearchField label={t.finding.label} bind:value={typed} class={extra} />
  {#if found.length > 0}
    <ul class="flex flex-col rounded-3xl surface">
      {#each found as name (name)}
        <li><LinkRow onclick={() => go(name)} {...lookOf(name)} title={titleOf(name)} note={whereOf(name)} /></li>
      {/each}
    </ul>
  {:else if typed.trim() !== ''}
    <p class="text-13 text-muted" role="status">{t.finding.none}</p>
  {/if}
</div>
