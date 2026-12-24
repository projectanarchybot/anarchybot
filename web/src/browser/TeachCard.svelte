<script lang="ts">
  import { stopwatch } from '../lib/format'
  import type { BrowserCommand, TaughtStep } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import NameDialog from '../ui/NameDialog.svelte'
  import { stepSaid } from './steps'

  type Props = { name: string; steps: TaughtStep[]; since: number; send: (command: BrowserCommand) => void }
  let { name, steps, since, send }: Props = $props()

  let now = $state(Date.now())
  let naming = $state(false)

  $effect(() => {
    const ticking = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(ticking)
  })
</script>

{#snippet record(size: string, dot: string)}
  <span class={['flex flex-none items-center justify-center rounded-full border-2 border-red', size]}>
    <span class={['rounded-full bg-red', dot]}></span>
  </span>
{/snippet}

<section class="card flex-none" aria-labelledby="showing">
  <div class="flex items-center gap-3">
    <span class="flex size-9 flex-none items-center justify-center rounded-xl bg-red-soft">{@render record('size-[18px]', 'size-1.5')}</span>
    <h2 id="showing" class="min-w-0 flex-1 text-16 font-semibold">{t.browser.showing(name)}</h2>
    <span class="text-15 font-semibold text-red-ink tabular-nums">{stopwatch(now - since)}</span>
  </div>
  <ol aria-live="polite">
    {#each steps as step, index (index)}
      <li class="flex min-h-9 items-center gap-2.5 text-14">
        <span class="flex size-[22px] flex-none items-center justify-center rounded-full bg-green text-white"><Icon name="check" size={13} /></span>
        <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{stepSaid(step)}</span>
      </li>
    {/each}
    <li class="flex min-h-9 items-center gap-2.5 text-14 font-semibold">
      {@render record('size-[22px]', 'size-2')}
      {t.browser.nextStep}
    </li>
  </ol>
  <p class="text-13 text-muted">{t.browser.secrets}</p>
  <div class="flex justify-between">
    <Button look="quiet" class="h-11 px-4.5" onclick={() => send({ type: 'taught' })}>{t.browser.stop}</Button>
    <Button look="strong" class="h-11 px-4.5" onclick={() => (naming = true)}>{t.browser.finish}</Button>
  </div>
</section>

{#if naming}
  <NameDialog
    title={t.browser.nameTaught}
    onclose={() => (naming = false)}
    onsave={(given) => {
      naming = false
      send({ type: 'taught', name: given })
    }}
  />
{/if}
