<!-- The meeting being noted, as its conversation shows it while it is on. It is the sign that is
     always seen while something is heard. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Meter from '../ui/Meter.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import type { NotingSession } from './session.svelte'
  import { notingTitle } from './title'

  let { noting }: { noting: NotingSession } = $props()

  const app = useApp()
  const title = $derived(notingTitle(noting))
  const listening = $derived(noting.state === 'listening')
</script>

<section class="aside-card w-full" aria-label={title}>
  <div class="flex items-center gap-3">
    <IconTile icon="mic" tone="red" size={36} />
    <h3 class="min-w-0 flex-1 text-16 font-semibold">{title}</h3>
    <span class="flex-none text-15 font-semibold text-red-ink tabular-nums" role="timer">{stopwatch(noting.time)}</span>
  </div>

  {#if noting.state === 'finishing'}
    <p class="flex h-[18px] items-center gap-2 text-13 text-muted" role="status"><Spinner size={16} />{t.noting.rest}</p>
  {:else if noting.state !== 'failed'}
    <Meter value={noting.level} bars={48} color="var(--red)" height={18} />
  {/if}

  <p class="text-13 leading-[19px] text-muted">{t.noting.tell}</p>
  <p class="text-13 leading-[19px] text-red-ink empty:hidden" role="alert">{noting.asking ? t.noting.stillThere : noting.notice}</p>

  {#if noting.state === 'failed'}
    <Button class="h-11 self-end px-4.5" onclick={() => noting.close()}>{t.voice.close}</Button>
  {:else if noting.state !== 'finishing'}
    <div class="flex flex-wrap items-center justify-between gap-2">
      {#if noting.asking}
        <Button class="flex h-11 items-center gap-2 px-4" onclick={() => noting.goOn()}>
          <Icon name="play" size={16} />{t.noting.resume}
        </Button>
      {:else if noting.state === 'paused'}
        <Button class="flex h-11 items-center gap-2 px-4" disabled={noting.over || app.call !== undefined} onclick={() => void noting.resume()}>
          <Icon name="play" size={16} />{t.noting.resume}
        </Button>
      {:else}
        <Button class="flex h-11 items-center gap-2 px-4" disabled={!listening} onclick={() => noting.pause()}>
          <Icon name={more.pause} size={16} />{t.noting.pause}
        </Button>
      {/if}
      <Button look="strong" class="h-11 px-4.5" disabled={noting.state === 'starting'} onclick={() => void noting.finish()}>{t.noting.finish}</Button>
    </div>
  {/if}
</section>
