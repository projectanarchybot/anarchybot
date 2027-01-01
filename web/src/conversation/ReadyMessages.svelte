<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Approval, Waiting } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import AnswerButtons from './AnswerButtons.svelte'

  /** The messages ready to who waited: each is read, rewritten if wanted, and all go with one yes. */
  type Props = { approval: Approval }
  let { approval }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** The messages while the person rewrites them: nothing is sent meanwhile. */
  let editing = $state<Waiting[]>()
  let box = $state<HTMLElement>()

  async function focus(selector: string) {
    await tick()
    box?.querySelector<HTMLElement>(selector)?.focus()
  }

  async function open() {
    const worked = await asking.run(async () => (editing = await app.ask({ type: 'readyMessages', approvalId: approval.id })))
    if (worked) await focus('textarea')
  }

  async function close() {
    editing = undefined
    await focus('[data-change]')
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    const texts = editing?.map(({ id, words }) => ({ id, text: words }))
    const worked = await asking.run(() => app.ask({ type: 'readyMessages', approvalId: approval.id, texts }))
    if (worked) await close()
  }
</script>

<div class="contents" bind:this={box}>
  {#if editing && !approval.answer}
    <form class="flex flex-col gap-3" onsubmit={save}>
      {#each editing as one (one.id)}
        <label class="flex flex-col gap-1.5">
          <span class="text-13 font-semibold [overflow-wrap:anywhere]">{one.who}</span>
          <textarea class="control min-h-24 resize-y py-3 max-mid:text-16" maxlength="1000" required bind:value={one.words}></textarea>
        </label>
      {/each}
      <div class="flex gap-2">
        <Button look="outline" class="h-12 flex-1 mid:h-11" onclick={() => void close()}>{t.cancel}</Button>
        <Button type="submit" look="strong" class="h-12 flex-1 mid:h-11" inert={asking.busy}>{t.whoWaits.save}</Button>
      </div>
    </form>
  {:else}
    <!-- Always whole, however long: the person answers for exactly this. -->
    <code class="command max-h-50">{approval.command}</code>

    <AnswerButtons {approval} pair={{ allow: t.send, refuse: t.adjust.notNow }} />
    {#if app.participates && !approval.answer}
      <Button look="quiet" class="h-11 self-start px-3" data-change inert={asking.busy} onclick={() => void open()}>{t.whoWaits.change}</Button>
    {/if}
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</div>
