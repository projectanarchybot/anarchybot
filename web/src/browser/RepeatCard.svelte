<script lang="ts">
  import type { Agent, BrowserCommand, BrowserReplay } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Segments from '../ui/Segments.svelte'

  type Props = { agent: Agent; replay: BrowserReplay; send: (command: BrowserCommand) => void }
  let { agent, replay, send }: Props = $props()

  const waiting = $derived(replay.waiting)
</script>

<section class="card flex-none" aria-labelledby="repeating">
  <div class="flex items-center gap-3">
    <Bot {agent} size={40} state="working" />
    <div class="min-w-0 flex-1">
      <h2 id="repeating" class="text-16 font-semibold [overflow-wrap:anywhere]">{replay.name}</h2>
      <p class="text-13 font-medium text-green-ink" role="status">{t.browser.step(replay.step, replay.total)}</p>
    </div>
    <button type="button" class="flex size-10 flex-none items-center justify-center rounded-full border-2 border-red finger" aria-label={t.browser.stopRepeat} title={t.browser.stopRepeat} onclick={() => send({ type: 'stopRepeat' })}>
      <span class="size-[13px] rounded-[3px] bg-red"></span>
    </button>
  </div>
  <Segments lit={Array.from({ length: replay.total }, (_, index) => index < replay.step)} />
  <div class="flex items-start gap-2.5 rounded-2xl bg-orange-soft p-3.5 text-13 text-orange-ink">
    <Icon name={more.triangleAlert} size={18} />
    <p class="min-w-0 flex-1">
      {#if waiting?.for === 'yes'}{t.browser.mayTouch(agent.name, waiting.on)}
      {:else if waiting?.for === 'you'}{t.browser.yourTurn}
      {:else}{t.browser.changed(agent.name)}{/if}
    </p>
  </div>
  {#if waiting?.for === 'yes'}
    <div class="flex justify-between">
      <Button look="quiet" class="h-11 px-4.5" onclick={() => send({ type: 'allow', yes: false })}>{t.browser.no}</Button>
      <Button look="strong" class="h-11 px-4.5" onclick={() => send({ type: 'allow', yes: true })}>{t.browser.yes}</Button>
    </div>
  {/if}
</section>
