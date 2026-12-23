<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { Wait, Workspace } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Tag from '../ui/Tag.svelte'
  import { WATCHED } from './rules'
  import { moment, waitEnds } from './words'

  /** What the bots left for later, each to happen once. Nothing is shown while there is nothing. */
  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const cancelling = new Asking()
  const id = $props.id()

  let waits = $state.raw<Wait[]>([])
  let rows = $state<HTMLUListElement>()

  // Anything that happens may have changed them: a bot that left one, or came back to it.
  $effect(() => {
    void workspace
    app.ask({ type: 'waits' }).then(
      (latest) => (waits = latest),
      () => {},
    )
  })

  function about({ conversationId, when, of = '' }: Wait): string {
    const watched = when && WATCHED[when]
    if (watched === 'page') return t.routinesPage.watchingPage(of.replace(/^https?:\/\//, ''))
    if (watched === 'file') return t.routinesPage.watchingFile(of)
    // One of another project is not among the conversations of this one.
    return t.routinesPage.waitIn(workspace.conversations.find((one) => one.id === conversationId)?.title ?? '').trim()
  }

  async function cancel(wait: Wait, at: number) {
    if (!(await cancelling.run(async () => (waits = await app.ask({ type: 'cancelWait', id: wait.id }))))) return
    // The focus was on what left: it goes to what took its place.
    await tick()
    const left = rows?.querySelectorAll('button')
    left?.[Math.min(at, left.length - 1)]?.focus()
  }
</script>

{#if waits.length > 0}
  <section class="flex flex-col gap-1.5" aria-labelledby={id}>
    <h2 class="flex min-h-8 items-center text-16 font-semibold" {id}>{t.routinesPage.waitsTitle}</h2>
    <p class="text-13 text-muted">{t.routinesPage.waitsNote}</p>
    {#if cancelling.failure}<Alert>{cancelling.failure}</Alert>{/if}
    <ul class="flex flex-col rounded-3xl border border-line bg-card p-2" bind:this={rows}>
      {#each waits as wait, at (wait.id)}
        <li class="flex min-h-16 items-center gap-3 px-3.5 max-mid:flex-wrap max-mid:gap-y-1 max-mid:px-2 max-mid:py-2">
          <Bot agent={app.agent(wait.agentId)} size={40} state="resting" still />
          <a class="flex min-w-0 flex-1 flex-col self-stretch justify-center" href={conversationHref(wait.conversationId)}>
            <span class="truncate text-15 font-semibold max-mid:whitespace-normal">{wait.note}</span>
            <span class="truncate text-13 text-muted">{about(wait)}</span>
          </a>
          <div class="flex items-center gap-3 max-mid:w-full max-mid:justify-end">
            <Tag tall>{wait.when ? waitEnds(wait.until, now()) : moment(wait.until, now())}</Tag>
            <Button look="quiet" class="h-10 px-3 max-mid:h-11" aria-label={t.things.cancelNamed(wait.note)} onclick={() => void cancel(wait, at)}>{t.cancel}</Button>
          </div>
        </li>
      {/each}
    </ul>
  </section>
{/if}
