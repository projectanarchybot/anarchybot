<script module lang="ts">
  import { later } from '../lib/lazy'

  const limits = later(() => import('./PeopleLimits.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { plain, usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { PersonUse } from '../lib/protocol'
  import Initial from '../people/Initial.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  /** How full a bar is before it warns. */
  const NEARLY = 0.8

  /** `title` is the month, `total` what all of them spent of what may be. `rev` changes when something was spent. */
  type Props = { title: string; total: string; rev: number | undefined }
  let { title, total, rev }: Props = $props()

  const app = useApp()
  let changed = $state.raw<PersonUse[]>()
  /** The request of the window of limits, while it is open. */
  let changing = $state.raw<Asking>()

  const asked = latest(() => {
    void rev
    return () => app.ask({ type: 'peopleUse' }).then((people) => ((changed = undefined), people))
  })
  const people = $derived(changed ?? asked.value ?? [])
  const named = (one: PersonUse) => one.name || t.owner
  const share = (one: PersonUse) => (one.limitUsd ? Math.min(1, one.usedUsd / one.limitUsd) : 0)

  async function save(sending: Asking, limitsByPerson: { id: string; limitUsd?: number }[]) {
    const saved = await sending.run(async () => {
      for (const one of limitsByPerson) changed = await app.ask({ type: 'setPersonLimit', ...one })
    })
    if (saved && changing === sending) changing = undefined
  }
</script>

{#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
{#if people.length > 1}
  <section class="card flex-none gap-3! rounded-3xl!" aria-label={title}>
    <header class="flex items-center gap-3">
      <Icon name="chartColumn" color="blue" size={32} />
      <h2 class="flex-1 text-16 font-semibold">{title}</h2>
      <span class="text-13 text-muted tabular-nums">{total}</span>
    </header>
    <ul class="flex flex-col gap-3">
      {#each people as one, index (one.id)}
        <li class="flex items-center gap-3">
          <Initial name={named(one)} tone={index} person={one.id} />
          <div class="flex min-w-0 flex-1 flex-col gap-2">
            <p class="flex items-baseline gap-2">
              <span class="min-w-0 flex-1 truncate font-semibold">{named(one)}</span>
              <span class="text-13 tabular-nums">{one.limitUsd === undefined ? usd(one.usedUsd) : t.usagePage.byPerson.of(usd(one.usedUsd), plain(one.limitUsd))}</span>
            </p>
            {#if one.limitUsd !== undefined}
              <div class="h-2 overflow-hidden rounded-full bg-field" aria-hidden="true">
                <div class={['h-full rounded-full', share(one) > NEARLY ? 'bg-orange' : 'bg-blue']} style:width="{share(one) * 100}%"></div>
              </div>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    <Button class="h-11 self-start px-4.5" onclick={() => (changing = new Asking())}>{t.usagePage.byPerson.change}</Button>
  </section>
{/if}

{#if changing}
  {#await limits() then { default: PeopleLimits }}
    <PeopleLimits sending={changing!} people={people.filter((one) => !one.owner)} onclose={() => (changing = undefined)} onsave={(limits) => void save(changing!, limits)} />
  {/await}
{/if}
