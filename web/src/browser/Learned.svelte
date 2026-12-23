<script lang="ts">
  import type { BrowserCommand, Taught } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  type Props = {
    name: string
    learned: Taught[]
    /** There is a page to show on, and nothing is being shown or repeated. */
    ready: boolean
    send: (command: BrowserCommand) => void
  }
  let { name, learned, ready, send }: Props = $props()
</script>

<section class="card flex-none" aria-labelledby="learned">
  <h2 id="learned" class="text-15 font-semibold">{t.browser.learned(name)}</h2>
  {#if learned.length > 0}
    <ul class="flex flex-col gap-1">
      {#each learned as one (one.id)}
        <li class="flex items-center gap-1">
          <span class="min-w-0 flex-1 truncate text-14">{one.name}</span>
          <IconButton icon={more.repeat} label={t.browser.repeat(one.name)} size={44} disabled={!ready} onclick={() => send({ type: 'repeat', id: one.id })} />
          <IconButton icon="trash" label={t.browser.forget(one.name)} size={44} look="muted" onclick={() => send({ type: 'forget', id: one.id })} />
        </li>
      {/each}
    </ul>
  {/if}
  <Button class="h-11 flex-none px-4.5" disabled={!ready} onclick={() => send({ type: 'teach' })}>{t.browser.teach}</Button>
</section>
