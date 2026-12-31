<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { usd } from '../../lib/format'
  import { t } from '../../lib/page-texts'
  import type { BotTrials } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import IconButton from '../../ui/IconButton.svelte'

  /** Questions with what is expected, asked of the bot after a change to it. */
  type Props = { agentId: string; name: string; projectId: string; onclose: () => void }
  let { agentId, name, projectId, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** As many as the server takes. */
  const MOST = 10

  type Row = { key: number; ask: string; expect: string; answer?: string; former?: string }
  let rows = $state<Row[]>([])
  let cost = $state<number>()
  let loaded = $state(false)
  let running = $state(false)
  let made = 0

  const row = (one: { ask: string; expect: string; answer?: string; former?: string }): Row => ({ ...one, key: made++ })
  const written = () => rows.filter((one) => one.ask.trim() !== '').map(({ ask, expect }) => ({ ask: ask.trim(), expect: expect.trim() }))

  function show(told: BotTrials) {
    rows = told.trials.map(row)
    if (rows.length === 0) rows = [row({ ask: '', expect: '' })]
    cost = told.cost
    loaded = true
  }

  void asking.run(async () => show(await app.ask({ type: 'botTrials', agentId })))

  async function run() {
    const trials = written()
    if (!loaded || trials.length === 0) return
    running = true
    await asking.run(async () => {
      await app.ask({ type: 'putBotTrials', agentId, trials })
      show(await app.ask({ type: 'runBotTrials', agentId, projectId }))
    })
    running = false
  }

  async function save() {
    if (loaded && (await asking.run(async () => show(await app.ask({ type: 'putBotTrials', agentId, trials: written() }))))) onclose()
  }
</script>

<Dialog title={t.prepared.tryTitle(name)} submitLabel={running ? t.prepared.running : t.prepared.run} busy={asking.busy} dimmed {onclose} onsubmit={() => void run()}>
  {#snippet middle()}
    <Button class="h-10 px-4.5 max-mid:h-13" onclick={() => void save()}>{t.form.save}</Button>
  {/snippet}
  <div class="flex flex-col gap-4">
    <p class="text-13 text-muted">{t.prepared.tryNote}</p>
    {#each rows as one, at (one.key)}
      <fieldset class="flex flex-col gap-2">
        <legend class="sr-only">{t.prepared.question(at + 1)}</legend>
        <div class="flex items-center gap-2">
          <input class="control h-11 min-w-0 flex-1 max-mid:text-16" aria-label={t.prepared.question(at + 1)} placeholder={t.prepared.question(at + 1)} maxlength={1000} bind:value={one.ask} />
          <IconButton icon="x" label={t.prepared.drop(at + 1)} size={44} onclick={() => (rows = rows.filter((other) => other !== one))} />
        </div>
        <input class="control h-11 max-mid:text-16" aria-label={t.prepared.expect} placeholder={t.prepared.expect} maxlength={1000} bind:value={one.expect} />
        {#if one.answer !== undefined}
          <div class="flex flex-col gap-2 rounded-[18px] bg-field px-3.5 py-3">
            <p class="[overflow-wrap:anywhere]"><span class="block text-13 text-muted">{t.prepared.answered}</span>{one.answer}</p>
            {#if one.former !== undefined}
              <p class="text-muted [overflow-wrap:anywhere]"><span class="block text-13">{t.prepared.before}</span>{one.former}</p>
            {/if}
          </div>
        {/if}
      </fieldset>
    {/each}
    {#if loaded && rows.length < MOST}
      <Button look="quiet" class="h-11 self-start px-3" onclick={() => (rows = [...rows, row({ ask: '', expect: '' })])}>{t.prepared.another}</Button>
    {/if}
    <p class="text-13 text-muted" role="status">
      {t.prepared.cost(written().length)}
      {#if cost !== undefined}{t.prepared.last(usd(cost))}{/if}
    </p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
