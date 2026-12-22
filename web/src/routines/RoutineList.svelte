<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { appOf } from '../lib/apps'
  import { now } from '../lib/clock.svelte'
  import type { Routine } from '../lib/protocol'
  import { NEW_ROUTINE_ID, routineHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AppIcon from '../ui/AppIcon.svelte'
  import Bot from '../ui/Bot.svelte'
  import Switch from '../ui/Switch.svelte'
  import { describeWhen, standing } from './words'

  /** `byApp` on the page of a bot, where who does them is already said. */
  type Props = { routines: Routine[]; selected?: string; byApp?: boolean; onturn: (routine: Routine, on: boolean) => void }
  let { routines, selected, byApp = false, onturn }: Props = $props()

  const app = useApp()
</script>

<ul class="@container flex flex-col gap-2 max-mid:gap-2.5">
  {#each routines as routine (routine.id)}
    {const current = $derived(routine.id === selected)}
    <li
      class={[
        'flex min-h-18 items-center gap-3 rounded-[20px] max-mid:surface max-mid:pr-3.5',
        // On the page of a bot the list is inside a card, whose padding it lines up with.
        !byApp && 'mid:pr-3.5',
        current ? 'bg-field' : 'mid:hover:bg-field/60',
      ]}
    >
      <a
        href={routineHref(routine.id)}
        class={['flex min-w-0 flex-1 items-center gap-3.5 self-stretch rounded-[20px] py-3 max-mid:pl-3.5', !byApp && 'mid:pl-3.5']}
        aria-current={current ? 'page' : undefined}
      >
        {#if byApp}<AppIcon app={appOf('rotinas')} size={40} />{:else}<Bot agent={app.agent(routine.agentId)} size={40} />{/if}
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-15 font-semibold">{routine.name}</span>
          <span class="truncate text-13 text-muted">{describeWhen(routine.when)}</span>
        </span>
        <!-- Where there is little room only what went wrong is said beside the name. -->
        <span class={['flex-none text-13 text-muted', !routine.off && '@max-[479px]:sr-only', routine.off && 'max-w-40 text-right']}>
          {standing(routine, now())}
        </span>
      </a>
      <Switch
        disabled={!app.participates}
        aria-label={t.routinesPage.turn(routine.name)}
        checked={routine.on}
        onchange={(event) => onturn(routine, event.currentTarget.checked)}
      />
    </li>
  {:else}
    <li class="flex flex-col items-start gap-3 rounded-[26px] border border-line bg-card p-6">
      <p class="text-muted">{t.routinesPage.none}</p>
      {#if !narrow.current && app.participates}<a class="font-medium text-blue-ink underline" href={routineHref(NEW_ROUTINE_ID)}>{t.routinesPage.add}</a>{/if}
    </li>
  {/each}
</ul>
