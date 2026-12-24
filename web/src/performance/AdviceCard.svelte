<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { everyItem } from '../lib/everyItem'
  import type { Advice } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** The one thing worth a look: a bot with too much in hand, and who can take some of it. */
  let { advice }: { advice: Advice } = $props()

  const app = useApp()
  const sharing = new Asking()
  const busy = $derived(app.agent(advice.busy))
  const free = $derived(app.agent(advice.free))
  const helper = $derived(app.agent(app.assistantId ?? advice.free))

  /** Every other task not begun goes to the other, the latest first. */
  const share = () =>
    sharing.run(async () => {
      const waiting = await everyItem(app, { stage: 'todo', agentId: advice.busy })
      for (const item of waiting.reverse().filter((_, index) => index % 2 === 0)) {
        await app.ask({ type: 'saveItem', item: { id: item.id, agent: free.name, version: item.version } })
      }
    })
</script>

<section class="flex flex-col gap-3 rounded-3xl bg-orange-soft p-4">
  <div class="flex items-start gap-3">
    <Bot agent={helper} size={40} />
    <div class="min-w-0 flex-1">
      <h2 class="font-semibold">{t.performance.heavyTitle(busy.name)}</h2>
      <p class="text-13">
        {advice.late > 0 ? t.performance.lateText(advice.late, advice.withDay) : t.performance.lineText(advice.line)}
        {t.performance.freeText(free.name, advice.freeLine)}
      </p>
    </div>
  </div>
  {#if sharing.failure}<Alert>{sharing.failure}</Alert>{/if}
  {#if app.participates}
    <Button look="strong" class="h-11 w-full" aria-busy={sharing.busy} onclick={() => void share()}>{t.performance.share(free.name)}</Button>
  {/if}
</section>
