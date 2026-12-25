<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { BotSource, BotsRead, FileProblem } from '../lib/protocol'
  import { ABOUT, agentHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { slim } from './attached'
  import Received from './Received.svelte'
  import { notesIn } from './sources'

  /**
   * What was picked, from reading it to having it here. A folder of another program first asks
   * what to bring; then everything chosen is shown whole before it is accepted.
   */
  /** `ready` names the ready thing it is, and `note` says what that one may do. */
  type Props = { picked: BotSource[] | FileProblem; folder?: boolean; ready?: string; note?: string; onclose: () => void; ondone?: () => void }
  let { picked, folder = false, ready, note, onclose, ondone = onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  const picks = untrack(() => (typeof picked === 'string' ? [] : picked.map(slim)))
  const files = picks.map((one) => one.source)
  let read = $state.raw<BotsRead>()
  let problem = $state(untrack(() => (typeof picked === 'string' ? picked : undefined)))
  /** A folder is chosen from before it is read through. */
  let choosing = $state(untrack(() => folder))
  /** One for each bot and then each skill of nobody. */
  let taken = $state<boolean[]>([])
  let memories = $state(false)

  const notes = $derived(read ? notesIn(read.memories) : 0)
  const chosen = $derived(taken.flatMap((is, at) => (is ? [at] : [])))
  const count = $derived(chosen.length + (memories ? 1 : 0))

  if (files.length > 0) {
    void asking.run(async () => {
      const told = await app.ask({ type: 'readBots', files })
      problem = told.problem
      if (told.problem) return
      taken = [...told.bots, ...told.skills].map(() => true)
      // With nothing to turn on, the memories are all there is to bring.
      memories = !folder || taken.length === 0
      read = told
    })
  }

  const accept = () =>
    void asking.run(async () => {
      const agentId = newId()
      if (chosen.length > 0) {
        const kept = await Promise.all(picks.map((one) => one.keep((file) => app.keepSkillFile(file))))
        await app.ask({ type: 'acceptBots', files: kept, chosen, agentId, ready })
      }
      if (memories && read?.memories) await app.ask({ type: 'importMemory', text: read.memories })
      ondone()
      if (chosen.some((at) => at < (read?.bots.length ?? 0))) location.hash = agentHref(agentId)
      else if (memories && read?.memories) location.hash = ABOUT
    })
</script>

<Ask title={choosing ? t.sharing.bringTitle : t.sharing.receiveTitle} {onclose}>
  {#if problem}
    <Alert>{t.sharing.problems[problem]}</Alert>
  {:else if !read}
    {#if !asking.failure}<span class="self-center"><Spinner label={t.settingsPage.loading} /></span>{/if}
  {:else if choosing}
    <div class="flex flex-col">
      {#each read.bots as bot, at (at)}
        <CheckRow name={bot.name} detail={bot.routines.length > 0 ? t.sharing.nameWayRoutines(bot.routines.length) : t.sharing.nameAndWay} bind:checked={taken[at]!} />
      {/each}
      {#each read.skills as skill, at (at)}
        <CheckRow name={skill.name} detail={t.sharing.oneSkill} bind:checked={taken[read.bots.length + at]!} />
      {/each}
      {#if read.memories}<CheckRow name={t.sharing.memories(notes)} detail={t.sharing.reviewEach} bind:checked={memories} />{/if}
    </div>
    <p class="text-13 text-muted">{t.sharing.allOff}</p>
  {:else}
    <Received {read} {chosen} {note} />
    {#if memories && read.memories}
      <p class="text-13 text-muted">{t.sharing.memories(notes)}. {t.sharing.reviewEach}.</p>
    {/if}
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    {#if read && choosing}
      <Button look="strong" class="h-10 px-4.5" onclick={count > 0 ? () => (choosing = false) : undefined}>{t.sharing.bring(count)}</Button>
    {:else if read}
      <Button look="strong" class="h-10 px-4.5" aria-busy={asking.busy} onclick={accept}>{t.sharing.accept}</Button>
    {/if}
  {/snippet}
</Ask>
