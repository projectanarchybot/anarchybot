<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { Routine } from '../lib/protocol'
  import { routineHref } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RoutineSwitch from './RoutineSwitch.svelte'
  import { watchNote } from './watch'

  type Props = { watches: Routine[]; selected?: string; onturn: (routine: Routine, on: boolean) => void; onadd: () => void }
  let { watches, selected, onturn, onadd }: Props = $props()

  const app = useApp()
  const id = $props.id()
</script>

<section class="flex flex-col gap-3 rounded-3xl border border-line bg-card p-5" aria-labelledby={id}>
  <header class="flex items-center gap-3">
    <IconTile icon={more.eye} tone="yellow" />
    <h2 class="flex-1 text-16 font-semibold" {id}>{t.watches.title}</h2>
    {#if app.participates}
      <Button class="flex h-11 items-center gap-2 px-4" onclick={onadd}><Icon name="plus" size={16} />{t.watches.add}</Button>
    {/if}
  </header>
  {#if watches.length > 0}
    <ul class="flex flex-col gap-3">
      {#each watches as routine (routine.id)}
        <li class={['flex min-h-15 items-center gap-3 rounded-[18px] bg-field px-3.5', !routine.on && 'text-muted']}>
          <span class={['flex-none', !routine.on && 'opacity-60']}><Bot agent={app.agent(routine.agentId)} size={36} state="resting" still /></span>
          <a class="flex min-w-0 flex-1 flex-col justify-center self-stretch py-2" href={routineHref(routine.id)} aria-current={routine.id === selected ? 'page' : undefined}>
            <span class="truncate font-semibold">{routine.name}</span>
            <span class="truncate text-13 text-muted max-mid:whitespace-normal">{watchNote(routine, now())}</span>
          </a>
          <RoutineSwitch {routine} {onturn} />
        </li>
      {/each}
    </ul>
  {:else}
    <p class="text-13 text-muted">{t.watches.none}</p>
  {/if}
</section>
