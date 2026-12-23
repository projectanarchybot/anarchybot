<script lang="ts">
  import type { AgentColor } from '../lib/protocol'
  import Count from './Count.svelte'
  import Icon from './Icon.svelte'
  import IconTile from './IconTile.svelte'
  import type { IconSource } from './icons'
  import { more } from './moreIcons'

  type Props = {
    href: string
    icon: IconSource
    tone: AgentColor
    title: string
    /** How it stands, without opening it. */
    note: string
    /** Things in it that need the person. */
    count?: number
  }
  let { href, icon, tone, title, note, count = 0 }: Props = $props()
</script>

<!-- One place to go, in a list of them. -->
<a {href} class="flex h-17 items-center gap-3 rounded-3xl px-3.5">
  <IconTile {icon} {tone} size={38} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="text-15 font-medium">{title}</span>
    <span class="truncate text-13 text-muted">{note}</span>
  </span>
  {#if count > 0}<Count value={count} />{:else}<Icon name={more.chevronRight} class="text-muted" />{/if}
</a>
