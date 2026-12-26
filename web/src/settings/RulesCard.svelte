<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Rule } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { marked } from './finding.svelte'

  /** What the person asks of all the bots, in their own words. */
  const app = useApp()
  const changing = new Asking()

  let rules = $state.raw<Rule[]>([])
  let written = $state('')

  const load = () => app.ask({ type: 'rules' }).then((told) => (rules = told))
  const opening = changing.run(load)

  async function add() {
    const text = written.trim()
    if (!text) return
    // Written before the list came, it waits for it instead of being lost.
    await opening
    const done = await changing.run(async () => {
      await app.ask({ type: 'addRule', text })
      await load()
    })
    if (done) written = ''
  }

  function remove(id: string) {
    void changing.run(async () => {
      await app.ask({ type: 'removeRule', id })
      await load()
    })
  }
</script>

<section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="rules-title" tabindex="-1" {@attach marked('regras')}>
  <div class="flex items-center gap-3">
    <IconTile icon="hand" tone="orange" />
    <h2 class="flex-1 text-16 font-semibold" id="rules-title">{t.rules.title}</h2>
  </div>
  <p class="text-13 text-muted">{t.rules.help}</p>
  {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
  <ul class="flex flex-col empty:hidden">
    {#each rules as { id, text } (id)}
      <li class="flex min-h-11 items-center gap-2">
        <p class="min-w-0 flex-1 [overflow-wrap:anywhere]">{text}</p>
        {#if app.participates}<IconButton icon="x" label={t.rules.remove(text)} size={40} onclick={() => remove(id)} />{/if}
      </li>
    {/each}
  </ul>
  {#if app.participates}
    <form
      class="flex flex-wrap gap-2"
      onsubmit={(event) => {
        event.preventDefault()
        void add()
      }}
    >
      <input class="control h-11 min-w-56 flex-1 max-mid:text-16" autocomplete="off" maxlength="300" aria-label={t.rules.title} placeholder={t.rules.placeholder} bind:value={written} />
      <Button class="ml-auto h-11 px-4" type="submit" inert={changing.busy}>{t.rules.add}</Button>
    </form>
  {/if}
</section>
