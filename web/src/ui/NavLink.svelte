<script lang="ts">
  import Count from './Count.svelte'
  import Icon from './Icon.svelte'
  import type { IconName } from './icons'

  /** A line of the menu beside, marked when its page is the one on screen. */
  type Props = { icon: IconName; label: string; href: string; current: boolean; count?: number }
  let { icon, label, href, current, count = 0 }: Props = $props()
</script>

<a
  class={[
    'flex h-10.5 w-full flex-none items-center gap-3 rounded-[14px] px-3 font-medium',
    current ? 'bg-card shadow-[0_1px_3px_#0000001a]' : 'text-muted hover:text-ink',
  ]}
  {href}
  aria-current={current ? 'page' : undefined}
>
  <Icon name={icon} />
  <span class="flex-1">{label}</span>
  {#if count > 0}<Count value={count} />{/if}
</a>
