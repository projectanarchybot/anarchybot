<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Answer, Request } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import HoldButton from '../ui/HoldButton.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { sends, together } from './describe'
  import { Many } from './many.svelte'
  import RefuseWhy from './RefuseWhy.svelte'
  import { iconOf, whatOf } from './told'

  /** What waits for the person in the open conversation, two or more, the oldest first. */
  type Props = { requests: Request[] }
  let { requests }: Props = $props()

  const app = useApp()
  const many = new Many(app, () => requests)
  const opened = new SvelteSet<string>()
  /** The one the person is saying why not to. */
  let saying = $state<string>()
  /** Each line on the screen, and the room it has. */
  const widths = $state<Record<string, number>>({})
  const lines: Record<string, HTMLElement | undefined> = $state({})

  const several = $derived(new Set(requests.map((one) => one.agentId)).size > 1)
  const rows = $derived(
    requests.map(({ approval, agentId }) => {
      const { id, kind, target, command, reason, eachTime, cost, weight } = approval
      const out = sends(approval)
      const what = whatOf(approval)
      // What it spends is read before the yes, so it comes first.
      const line = cost === undefined ? what : `${t.spends(cost)} · ${what}`
      const shown = lines[id]
      return {
        id,
        approval,
        agentId,
        eachTime,
        spends: cost !== undefined,
        alone: !together(approval),
        held: weight === 'hold',
        icon: iconOf(approval),
        title: out ? (command ? t.mayISend : target) : t.requestNames[kind],
        yes: out ? t.send : t.authorize,
        line,
        more: reason === line ? undefined : reason,
        // Until it is measured, it counts as cut.
        cut: !shown || shown.scrollWidth > (widths[id] ?? 0),
      }
    }),
  )
  const eligible = $derived(rows.filter((row) => !row.alone))
  /** Nobody says yes to what the screen cut. */
  const unread = $derived(eligible.filter((row) => row.cut && !opened.has(row.id)))

  const reply = (answer: Answer, id: string) => many.reply(answer, [id])
  const left = (of: typeof rows) => of.map((row) => row.id).filter((id) => !many.sent.has(id))
</script>

<details class="group rounded-[24px] surface px-4 pb-4 not-open:pb-0" aria-label={t.requests.waiting(requests.length)} open>
  <summary class="flex h-15 cursor-pointer list-none items-center gap-2.5 [&::-webkit-details-marker]:hidden">
    {#if requests[0]}<Bot agent={app.agent(requests[0].agentId)} size={32} state="waiting" />{/if}
    <h2 class="min-w-0 flex-1 text-16 font-semibold">{t.requests.waiting(requests.length)}</h2>
    <Icon name="chevronDown" class="mx-3 transition-transform duration-200 not-group-open:rotate-180" />
  </summary>

  <ul class="max-h-[45dvh] overflow-y-auto">
    {#each rows as row (row.id)}
      {const open = $derived(opened.has(row.id))}
      {const inert = $derived(many.still || many.sent.has(row.id))}
      <li class="flex flex-col border-t border-line py-2.5" aria-label={row.title}>
        <div class="flex min-h-11 items-center gap-x-3 max-mid:flex-wrap">
          {#if several}<Bot agent={app.agent(row.agentId)} size={40} state="waiting" />{:else}<IconTile icon={row.icon} tone="blue" size={40} />{/if}
          <div class="min-w-0 flex-1">
            <h3 class="font-semibold [overflow-wrap:anywhere]">{row.title}</h3>
            {#if !open}
              <p class="truncate text-13 text-muted" bind:this={lines[row.id]} bind:clientWidth={widths[row.id]}>{row.line}</p>
            {/if}
            {#if row.alone}<p class="text-13 text-orange-ink">{t.grouped.alone}</p>{/if}
          </div>
          <div class="flex items-center justify-end max-mid:w-full">
            {#if row.cut || row.more || open}
              <Button look="quiet" class="h-11 px-4" aria-expanded={open} onclick={() => (open ? opened.delete(row.id) : opened.add(row.id))}>
                {t.requests.read}
              </Button>
            {/if}
            <Button look="quiet" class="h-11 px-4" data-safe {inert} onclick={() => reply('refuse', row.id)}>{t.requests.no}</Button>
            {#if open || !row.cut}
              {#if row.held}
                <HoldButton class="ml-2 h-11" label={row.spends ? t.hold.pay : t.hold.authorize} working={row.spends ? t.hold.paying : t.hold.authorizing} phase={many.sent.has(row.id) ? 'busy' : 'idle'} busyLabel={t.sendingAnswer} doneLabel={t.answers.once} onheld={() => reply('once', row.id)} />
              {:else}
                <Button class="ml-2 h-11 px-4.5" {inert} onclick={() => reply('once', row.id)}>{row.yes}</Button>
              {/if}
            {/if}
          </div>
        </div>
        {#if open}
          {#if row.more}<p class="pt-2 text-13 text-muted [overflow-wrap:anywhere]">{row.more}</p>{/if}
          <code class="command mt-2 max-h-50">{row.line}</code>
          <div class="mt-1 flex flex-wrap gap-1 self-start">
            <Button look="quiet" class="h-11 px-4" aria-expanded={saying === row.id} onclick={() => (saying = saying === row.id ? undefined : row.id)}>{t.whyNot.open}</Button>
            <!-- A lasting yes would let the next one go without the held button. -->
            {#if !row.held}
              {#if !row.spends}
                <Button look="quiet" class="h-11 px-4" {inert} onclick={() => reply('turn', row.id)}>{t.authorizeTurn}</Button>
              {/if}
              {#if !row.eachTime}
                <Button look="quiet" class="h-11 px-4" {inert} onclick={() => reply('always', row.id)}>{t.authorizeAlways}</Button>
              {/if}
            {/if}
          </div>
          {#if saying === row.id}<RefuseWhy approval={row.approval} onback={() => (saying = undefined)} />{/if}
        {/if}
      </li>
    {/each}
  </ul>

  {#if many.asking.failure}<Alert>{many.asking.failure}</Alert>{/if}
  <div class="flex gap-2 pt-3">
    {#if unread.length > 0}
      <Button look="strong" class="h-11 px-4.5" onclick={() => unread.forEach((row) => opened.add(row.id))}>{t.requests.readFirst}</Button>
    {:else if eligible.length > 1}
      <Button look="strong" class="h-11 px-4.5" inert={many.still} onclick={() => many.reply('once', left(eligible), true)}>{t.requests.yesToAll(eligible.length)}</Button>
    {/if}
    <Button look="quiet" class="h-11 px-4.5" inert={many.still} onclick={() => many.reply('refuse', left(rows))}>{t.requests.noToAll}</Button>
  </div>
</details>
