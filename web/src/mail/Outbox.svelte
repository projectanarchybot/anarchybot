<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailLeaving } from '../lib/protocol'
  import { mailHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Pill from '../ui/Pill.svelte'
  import { nameOf } from './groups'

  /** What was sent and may still be stopped, and what could not go, on any page. */
  let { leaving }: { leaving: MailLeaving[] } = $props()

  const app = useApp()
  const stopping = new Asking()

  let now = $state(Date.now())
  // The server says how long is left when it says anything, which this clock then runs down.
  const ends = $derived(new Map(leaving.map((one) => [one.id, Date.now() + (one.left ?? 0)])))
  $effect(() => {
    if (ends.size === 0) return
    now = Date.now()
    const tick = setInterval(() => (now = Date.now()), 250)
    return () => clearInterval(tick)
  })

  const seconds = (id: string) => Math.ceil((ends.get(id)! - now) / 1000)
  const shown = $derived(leaving.filter((one) => one.failed !== undefined || seconds(one.id) > 0))
</script>

{#each shown as one (one.id)}
  <Pill>
    <div class="flex min-w-0 flex-1 flex-col pl-2">
      <span class="truncate text-14 leading-5 font-semibold text-white" role="status">
        {one.failed ? t.mailPage.notSent : t.mailPage.leaving(nameOf(one.to[0] ?? ''))}
      </span>
      <span class="truncate text-13 text-pill-muted tabular-nums">{one.failed ? nameOf(one.to[0] ?? '') : t.mailPage.seconds(seconds(one.id))}</span>
    </div>
    {#if one.failed}
      <Button look="light" class="h-11 px-4" onclick={() => (location.hash = mailHref(one.id))}>{t.mailPage.see}</Button>
    {:else if app.participates}
      <Button look="light" class="h-11 px-4" onclick={() => void stopping.run(() => app.ask({ type: 'unsendMail', id: one.id }))}>{t.mailPage.undo}</Button>
    {/if}
  </Pill>
{/each}
{#if stopping.failure}<Alert>{stopping.failure}</Alert>{/if}
