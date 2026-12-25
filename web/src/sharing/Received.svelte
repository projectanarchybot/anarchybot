<script lang="ts">
  import type { BotsRead, ShownSkill } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import LockNote from '../ui/LockNote.svelte'
  import ShownLine from './ShownLine.svelte'
  import TaskList from './TaskList.svelte'

  /** `chosen` counts over the bots first and then the skills of nobody. `note` says what may be done, where it is not nothing. */
  type Props = { read: BotsRead; chosen: number[]; note?: string }
  let { read, chosen, note }: Props = $props()

  const bots = $derived(read.bots.filter((_, at) => chosen.includes(at)))
  const loose = $derived(read.skills.filter((_, at) => chosen.includes(read.bots.length + at)))
</script>

{#snippet texts(skills: ShownSkill[], way: string)}
  <div class="flex flex-col gap-3 px-3.5 [overflow-wrap:anywhere]">
    {#if way}
      <div class="flex flex-col">
        <h4 class="font-semibold">{t.sharing.way}</h4>
        <p class="text-13 whitespace-pre-wrap">{way}</p>
      </div>
    {/if}
    {#each skills as skill, at (at)}
      <div class="flex flex-col">
        <h4 class="font-semibold">{skill.name}</h4>
        <p class="text-13 text-muted">{skill.about}</p>
        <p class="text-13 whitespace-pre-wrap">{skill.text}</p>
        {#if skill.files.length > 0}<p class="text-13 text-muted">{skill.files.join(', ')}</p>{/if}
      </div>
    {/each}
  </div>
{/snippet}

{#snippet knows(skills: ShownSkill[], way: string)}
  {#if skills.length > 0 || way}
    <ShownLine icon="bookOpen" tone="blue" title={skills.length > 0 ? t.sharing.learned(skills.length) : t.sharing.way} detail={t.sharing.readWhole} action={t.sharing.read}>
      {@render texts(skills, way)}
    </ShownLine>
  {/if}
{/snippet}

{#if read.hidden}<Alert>{t.sharing.hidden}</Alert>{/if}
{#if read.long}<Alert>{t.sharing.long}</Alert>{/if}
{#each bots as bot, at (at)}
  {const count = $derived(bot.routines.length + bot.automations.length)}
  <div class="flex items-center gap-3.5">
    <Bot agent={bot} size={56} state="resting" />
    <div class="flex min-w-0 flex-col">
      <h3 class="truncate text-18 font-semibold">{bot.name}</h3>
      <p class="truncate text-13 text-muted">{bot.role}</p>
    </div>
  </div>
  {@render knows(bot.skills, bot.way)}
  {#if count > 0}
    <ShownLine
      icon="alarmClock"
      tone="orange"
      title={bot.automations.length > 0 ? t.sharing.routinesAndMore(count) : t.sharing.routines(count)}
      detail={t.sharing.arriveOff}
      action={t.sharing.see}
    >
      <TaskList tasks={[...bot.routines, ...bot.automations]} />
    </ShownLine>
  {/if}
{/each}
{@render knows(loose, '')}
{#if read.ignored.length > 0}<p class="text-13 text-muted [overflow-wrap:anywhere]">{t.sharing.ignored(read.ignored.join(', '))}</p>{/if}
{#if bots.length > 0}
  {const only = $derived(bots.length === 1 ? bots[0] : undefined)}
  <LockNote text={note ?? (only ? t.sharing.noPermission(only.name) : t.sharing.noPermissions)} />
{/if}
