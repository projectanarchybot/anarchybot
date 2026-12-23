<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { AgentColor } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'

  type Props = { icon: IconName; tone: AgentColor; title: string; detail: string; action: string; children: Snippet }
  let { icon, tone, title, detail, action, children }: Props = $props()

  let open = $state(false)
  const id = $props.id()
</script>

<!-- One part of what arrives, and all of it on touch. -->
<div class="flex min-h-15 flex-none items-center gap-3 rounded-[18px] bg-field px-3.5">
  <IconTile {icon} {tone} size={36} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate font-semibold">{title}</span>
    <span class="truncate text-13 text-muted">{detail}</span>
  </span>
  <Button class="h-11 px-4" aria-expanded={open} aria-controls={id} onclick={() => (open = !open)}>{action}</Button>
</div>
<div {id} hidden={!open} class="flex-none">
  {#if open}{@render children()}{/if}
</div>
