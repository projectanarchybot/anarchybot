<script lang="ts">
  import { timeOfDay } from '../lib/format'
  import { amountIn } from '../lib/page-format'
  import type { Item } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  /** What is due today: appointments, reminders, bills and the rest, by the hour. */
  type Props = { due: Item[] }
  let { due }: Props = $props()

  const LOOKS = {
    appointment: { icon: more.mapPin, tone: 'blue' },
    bill: { icon: more.receipt, tone: 'green' },
    subscription: { icon: more.receipt, tone: 'green' },
    contact: { icon: more.gift, tone: 'violet' },
    reminder: { icon: more.bell, tone: 'violet' },
  } as const
  const OTHERS = { icon: 'calendarClock', tone: 'field' } as const

  /** How a Pix code to be pasted begins. */
  const PIX = '000201'
  // Only secure pages may write to the clipboard.
  const canCopy = 'clipboard' in navigator
  let copied = $state<string>()

  function about(item: Item): string {
    const amount = item.data.amount as { cents: number; currency: string } | undefined
    const where = item.data.where as string | undefined
    return [amount && amountIn(amount.cents, amount.currency), where, item.text.split('\n')[0]].filter(Boolean).join('. ')
  }

  async function copy(id: string, code: string) {
    await navigator.clipboard.writeText(code)
    copied = id
  }
</script>

<section class="flex flex-none flex-col gap-1" aria-labelledby="today">
  <h2 class="text-16 font-semibold" id="today">{t.homePage.today}</h2>
  <ul>
    {#each due as item (item.id)}
      {const look = $derived(LOOKS[item.kind as keyof typeof LOOKS] ?? OTHERS)}
      {const code = $derived(item.data.pay_code as string | undefined)}
      {const note = $derived(about(item))}
      <li class="flex min-h-14 items-center gap-4 max-mid:gap-3">
        <span class="w-12 flex-none tabular-nums">{item.dueAt ? timeOfDay(item.dueAt) : ''}</span>
        <IconTile {...look} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate leading-5 font-semibold">{item.kind === 'bill' ? t.homePage.due(item.title) : item.title}</span>
          {#if note}<span class="truncate text-13 text-muted">{note}</span>{/if}
        </span>
        {#if code && canCopy}
          <Button class="h-11 flex-none px-4" onclick={() => void copy(item.id, code)}>
            {copied === item.id ? t.copied : code.startsWith(PIX) ? t.homePage.copyPix : t.homePage.copyCode}
          </Button>
        {/if}
      </li>
    {/each}
  </ul>
  <span class="sr-only" role="status">{copied ? t.copied : ''}</span>
</section>
