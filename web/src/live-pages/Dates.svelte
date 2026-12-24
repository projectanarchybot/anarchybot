<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { BlockBody } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import { dayTone } from './days'

  type Props = { body: Extract<BlockBody, { kind: 'dates' }>; agenda?: string }
  let { body, agenda }: Props = $props()

  const app = useApp()
  const botNamed = (name = '') => app.workspace?.agents.find((one) => one.name.toLowerCase() === name.toLowerCase())
</script>

<!-- What comes, the nearest in the colour that says how near. -->
<div class="flex min-h-8 items-center gap-2">
  <h2 class="min-w-0 flex-1 text-16 font-semibold">{body.title}</h2>
  {#if agenda}<a class="px-2 text-14 text-muted" href={agenda}>{t.teams.agenda}</a>{/if}
</div>
<ul class="flex flex-col gap-1">
  {#each body.items as item, at (at)}
    {const { label, tone } = $derived(dayTone(item.day, t.language))}
    {const bot = $derived(botNamed(item.bot))}
    <li class="flex h-15 items-center gap-3.5">
      <span class={['flex h-12 w-14 flex-none items-center justify-center rounded-2xl text-13 font-semibold', tone]}>{label}</span>
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="truncate font-semibold">{item.title}</span>
        {#if item.note}<span class="truncate text-13 text-muted">{item.note}</span>{/if}
      </span>
      {#if bot}<Bot agent={bot} size={32} state="resting" still />{/if}
    </li>
  {/each}
</ul>
