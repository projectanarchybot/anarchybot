<script lang="ts">
  import { tick } from 'svelte'
  import { useApp, wide, narrow } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { AgentColor } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconSource } from '../ui/icons'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import { CARDS, everyCard, keptHome, standardOf, type CardKey } from './cards'
  import { reorders } from './reorder'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const titleId = $props.id()
  const asking = new Asking()

  const standard = $derived(standardOf(!wide.current && !narrow.current))
  const own = app.order.way?.home
  // A copy: nothing is kept before "Salvar".
  let order = $state.raw<CardKey[]>(everyCard(own, standardOf(!wide.current && !narrow.current)))
  let hidden = $state.raw<ReadonlySet<CardKey>>(new Set(CARDS.filter((one) => own?.hidden.includes(one))))
  let said = $state('')
  let list = $state<HTMLElement>()

  const shown = $derived(order.filter((one) => !hidden.has(one)))
  const rows = $derived([...shown, ...order.filter((one) => hidden.has(one))])

  const LOOKS: Record<CardKey, { icon: IconSource; color: AgentColor | 'red' }> = {
    flows: { icon: 'waypoints', color: 'pink' },
    working: { icon: 'users', color: 'violet' },
    today: { icon: 'calendar', color: 'red' },
    firstSteps: { icon: 'listChecks', color: 'green' },
    month: { icon: 'chartColumn', color: 'blue' },
    week: { icon: 'calendarClock', color: 'violet' },
    ready: { icon: more.fileText, color: 'yellow' },
    coming: { icon: 'alarmClock', color: 'orange' },
    canDo: { icon: 'sparkle', color: 'violet' },
  }
  const names = $derived<Record<CardKey, string>>({
    flows: t.arrangeHome.flows,
    working: t.arrangeHome.working,
    today: t.homePage.today,
    firstSteps: t.firstSteps.title,
    month: t.arrangeHome.month,
    week: t.offering.weekTitle,
    ready: t.homePage.ready,
    coming: t.homePage.coming,
    canDo: t.homePage.canDo,
  })

  /** Takes a card to the place `to` among those shown. */
  function move(card: CardKey, to: number) {
    if (hidden.has(card) || shown.indexOf(card) === to) return
    const others = shown.filter((one) => one !== card)
    const next = [...others.slice(0, to), card, ...others.slice(to)]
    order = [...next, ...order.filter((one) => hidden.has(one))]
    said = t.arrangeHome.moved(names[card], next.indexOf(card) + 1)
  }

  async function step(card: CardKey, by: 1 | -1) {
    move(card, shown.indexOf(card) + by)
    await tick()
    // The focus stays on the arrow pressed, or on the other one at the end of the list.
    const arrows = [...(list?.querySelectorAll<HTMLButtonElement>(`[data-card="${card}"] > span > button`) ?? [])]
    const pressed = arrows[by < 0 ? 0 : 1]
    ;(pressed?.disabled ? arrows.find((one) => !one.disabled) : pressed)?.focus()
  }

  function show(card: CardKey, visible: boolean) {
    const next = new Set(hidden)
    if (visible) {
      next.delete(card)
      order = [...shown, card, ...order.filter((one) => next.has(one))]
    } else next.add(card)
    hidden = next
  }

  function reset() {
    order = [...standard]
    hidden = new Set()
  }

  async function save() {
    const home = keptHome(order, hidden, standard)
    if (await asking.run(() => app.ask({ type: 'way', set: { home } }))) onclose()
  }
</script>

<Modal labelledby={titleId} {onclose} width={420}>
  <DialogHeader title={t.arrangeHome.title} id={titleId} {onclose} />
  <p class="sr-only" role="status">{said}</p>
  <ul class="flex min-h-0 flex-col gap-3.5 overflow-y-auto px-6 pb-5 max-mid:px-5" bind:this={list} {@attach reorders((card, to) => move(card as CardKey, to))}>
    {#each rows as card (card)}
      {const on = $derived(!hidden.has(card))}
      {const at = $derived(shown.indexOf(card))}
      <li class="flex min-h-14 flex-none items-center gap-3 rounded-[18px] bg-field px-3 py-1.5 select-none data-held:outline-2 data-held:outline-blue max-mid:gap-2 max-mid:px-2.5" data-card={card}>
        <Icon name={LOOKS[card].icon} color={LOOKS[card].color} size={32} />
        <!-- Wraps: a phone has little room beside the arrows, and a name cut short does not say which card it is. -->
        <span class="min-w-0 flex-1 leading-5 font-semibold">{names[card]}</span>
        {#if on}
          <span class="flex flex-none">
            <IconButton icon="arrowUp" label={t.arrangeHome.up(names[card])} size={44} iconSize={16} disabled={at === 0} onclick={() => void step(card, -1)} />
            <IconButton icon={more.arrowDown} label={t.arrangeHome.down(names[card])} size={44} iconSize={16} disabled={at === shown.length - 1} onclick={() => void step(card, 1)} />
          </span>
        {/if}
        <Switch aria-label={t.arrangeHome.show(names[card])} bind:checked={() => on, (visible) => show(card, visible)} />
      </li>
    {/each}
  </ul>
  {#if asking.failure}<div class="px-6 pb-3 max-mid:px-5"><Alert>{asking.failure}</Alert></div>{/if}
  <div class="flex flex-none items-center justify-end gap-3 border-t border-line px-6 py-4 max-mid:px-5">
    <Button look="quiet" onclick={reset}>{t.arrangeHome.before}</Button>
    <Button look="strong" aria-busy={asking.busy} onclick={() => void save()}>{t.form.save}</Button>
  </div>
</Modal>
