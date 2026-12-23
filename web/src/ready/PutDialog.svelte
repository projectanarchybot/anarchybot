<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { newId } from '../lib/route'
  import ShownLine from '../sharing/ShownLine.svelte'
  import TaskList from '../sharing/TaskList.svelte'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import LockNote from '../ui/LockNote.svelte'
  import Select from '../ui/Select.svelte'
  import type { ReadyTaskCard } from './catalogue'
  import { r } from './words'

  /** What a routine, an automation or a flow does, read before it is accepted. Who does it is chosen here. */
  type Props = { card: ReadyTaskCard; workspace: Workspace; needs: string[]; onclose: () => void }
  let { card, workspace, needs, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const bots = $derived(choosable(workspace.agents))
  /** One for each step done by a bot: none is chosen before the person does. */
  let chosen = $state<string[]>([])
  const wanted = $derived(card.steps.filter((step) => step.bot).length)
  const complete = $derived(chosen.filter(Boolean).length === wanted)
  /** Where each step done by a bot is in `chosen`. */
  const places = $derived(card.steps.map((step, at) => (step.bot ? card.steps.slice(0, at).filter((one) => one.bot).length : undefined)))

  const accept = () =>
    void asking.run(async () => {
      const id = newId()
      await app.ask(card.put(workspace, id, $state.snapshot(chosen)))
      // Going to what was put takes this page and its dialog away.
      location.hash = card.href(id)
    })
</script>

{#snippet who(place: number, label: string)}
  <Select class="w-full" aria-label={label} value={chosen[place] ?? ''} onchoose={(id) => (chosen[place] = id)}>
    <option value="" disabled>{r.choose}</option>
    {#each bots as bot (bot.id)}<option value={bot.id}>{bot.name}</option>{/each}
  </Select>
{/snippet}

<Ask title={t.sharing.receiveTitle} {onclose}>
  <div class="flex items-center gap-3.5">
    <Icon name={card.icon} color={card.tone} size={56} />
    <div class="flex min-w-0 flex-col">
      <h3 class="truncate text-18 font-semibold">{card.title}</h3>
      <p class="text-13 text-muted">{card.detail}</p>
    </div>
  </div>
  {#if card.shown}
    <ShownLine
      icon={card.kind === 'routine' ? 'alarmClock' : 'zap'}
      tone="orange"
      title={card.kind === 'routine' ? t.sharing.routines(1) : r.oneAutomation}
      detail={r.arrivesOff}
      action={t.sharing.see}
    >
      <TaskList tasks={[card.shown]} />
    </ShownLine>
    {#if bots.length > 0}
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{r.who}</span>
        {@render who(0, r.who)}
      </div>
    {/if}
  {:else}
    <ol class="flex flex-col gap-3 px-3.5">
      {#each card.steps as step, at (at)}
        {const place = $derived(places[at])}
        <li class="flex flex-col gap-1.5">
          <span class="font-semibold">{step.title}</span>
          <span class="text-13 whitespace-pre-wrap">{step.task}</span>
          {#if place === undefined}
            <span class="text-13 text-muted">{r.you}</span>
          {:else if bots.length > 0}
            {@render who(place, r.whoStep(step.title ?? ''))}
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
  {#if bots.length === 0}<Alert>{r.noBots}</Alert>{/if}
  {#each needs as need (need)}<Alert>{need}</Alert>{/each}
  <LockNote text={r.nothingNew} />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" class="h-10 px-4.5" aria-busy={asking.busy} onclick={complete && bots.length > 0 ? accept : undefined}>{t.sharing.accept}</Button>
  {/snippet}
</Ask>
