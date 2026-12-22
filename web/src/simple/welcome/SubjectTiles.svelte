<script lang="ts">
  import type { Subject } from '../../lib/protocol'
  import { t } from '../../lib/page-texts'
  import Icon from '../../ui/Icon.svelte'
  import IconTile from '../../ui/IconTile.svelte'
  import { icons } from '../../ui/icons'
  import { more } from '../../ui/moreIcons'

  type Props = { chosen: Subject[] }
  let { chosen = $bindable() }: Props = $props()

  const tiles = [
    ['agenda', more.calendar, 'blue'],
    ['email', more.mail, 'orange'],
    ['money', more.receipt, 'green'],
    ['home', more.shoppingBasket, 'violet'],
    ['health', more.heartPulse, 'red'],
    ['travel', more.plane, 'blue'],
    ['studies', icons.bookOpen, 'violet'],
    ['news', more.newspaper, 'orange'],
  ] as const

  const toggle = (subject: Subject) =>
    (chosen = chosen.includes(subject) ? chosen.filter((one) => one !== subject) : [...chosen, subject])
</script>

<ul class="grid grid-cols-2 gap-3 max-mid:grid-cols-1 max-mid:gap-2.5">
  {#each tiles as [subject, icon, tone] (subject)}
    {const on = $derived(chosen.includes(subject))}
    <li>
      <button
        type="button"
        class={[
          'flex h-15 w-full items-center gap-3 rounded-[20px] border px-3 text-left max-mid:h-16',
          on ? 'border-2 border-blue' : 'border-line',
        ]}
        aria-pressed={on}
        onclick={() => toggle(subject)}
      >
        <IconTile {icon} {tone} />
        <span class="min-w-0 flex-1 text-14 font-medium">{t.subjects[subject]}</span>
        <span
          class={['flex size-6 flex-none items-center justify-center rounded-full', on ? 'bg-blue text-white' : 'border border-outline']}
          aria-hidden="true"
        >
          {#if on}<Icon name="check" size={14} />{/if}
        </span>
      </button>
    </li>
  {/each}
</ul>
