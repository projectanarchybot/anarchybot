<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import Learned from './Learned.svelte'
  import type { BrowserSession } from './session.svelte'

  type Props = { session: BrowserSession; agent: Agent; participates: boolean }
  let { session, agent, participates }: Props = $props()

  const page = $derived(session.page)
</script>

<section class="card flex-none" aria-labelledby="did">
  <h2 id="did" class="text-15 font-semibold">{t.browser.did(agent.name)}</h2>
  {#if page.log.length === 0}
    <p class="text-13 text-muted">{t.browser.nothing}</p>
  {:else}
    <ol class="flex flex-col gap-2.5">
      {#each page.log as { deed, on, ok, afterMs }, index (index)}
        <li class="flex items-center gap-2.5 text-14">
          <span class="flex w-5 flex-none justify-center">
            {#if ok === null}
              <span class="size-2.5 rounded-full bg-orange"></span>
            {:else}
              <span class={['flex size-5 flex-none items-center justify-center rounded-full text-white', ok ? 'bg-green' : 'bg-red']}>
                <Icon name={ok ? 'check' : 'x'} size={12} />
              </span>
            {/if}
          </span>
          <span class={['min-w-0 flex-1 truncate', ok === null && 'font-semibold']}>
            {t.browser.deeds[deed][ok === null ? 0 : 1]} {on}
            {#if ok === false}<span class="sr-only">({t.browser.failed})</span>{/if}
          </span>
          <span class="flex-none text-12 text-muted tabular-nums">{stopwatch(afterMs)}</span>
        </li>
      {/each}
    </ol>
  {/if}
</section>

<section class="card flex-none" aria-labelledby="stops">
  <h2 id="stops" class="flex items-center gap-2 text-15 font-semibold">
    <span class="flex text-orange-ink"><Icon name="hand" size={18} /></span>{t.browser.stops(agent.name)}
  </h2>
  <p class="text-13 text-muted">{t.browser.stopsText}</p>
</section>

<!-- What a picture cannot give to who does not see it. -->
<details class="card flex-none" ontoggle={(event) => event.currentTarget.open && session.send({ type: 'read' })}>
  <summary class="cursor-pointer text-15 font-semibold">{t.browser.read}</summary>
  {#if session.text !== undefined}<pre class="command mt-3 max-h-80">{session.text}</pre>{/if}
</details>

{#if participates && session.taught && session.taught.agentId === page.agentId}
  <Learned name={agent.name} learned={session.taught.learned} ready={page.open && !session.teaching && !page.replay} send={session.send} />
{/if}
