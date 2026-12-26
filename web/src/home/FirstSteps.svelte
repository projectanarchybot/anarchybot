<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import type { FirstSteps, Workspace } from '../lib/protocol'
  import { newAgentHref, newConversationHref, ROUTINES } from '../lib/route'
  import DoneMark from '../ui/DoneMark.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  /** Five things to learn by doing them, ticked by what really happened. */
  type Props = { steps: FirstSteps; workspace: Workspace; onclose: () => void }
  let { steps, workspace, onclose }: Props = $props()

  const app = useApp()

  const rows = $derived.by(() => {
    const bots = choosable(workspace.agents)
    const main = bots.find((one) => one.id === app.assistantId) ?? bots[0]
    const talk = main ? newConversationHref(main.id) : newAgentHref()
    const step = (key: keyof typeof t.firstSteps.rows, done: boolean, href: string, bot = '') => ({ key, done, href, said: done ? t.firstSteps.rows[key].done(bot) : t.firstSteps.rows[key].todo })
    return [
      step('bot', main !== undefined, newAgentHref(), main?.name),
      step('ask', steps.asked !== undefined, talk, steps.asked && app.agent(steps.asked).name),
      step('photo', steps.photo, talk),
      step('routine', steps.routine, ROUTINES),
      // Where the server cannot hear and speak there is no call to make.
      ...(app.voice ? [step('call', steps.called, talk)] : []),
    ]
  })
  const done = $derived(rows.filter((one) => one.done).length)
</script>

{#snippet words(row: (typeof rows)[number])}
  <!-- The tick is a drawing: who hears the screen is told in words which ones are done. -->
  {#if row.done}<span class="sr-only">{t.stepStatus.done}</span><DoneMark />{:else}<span class="size-6 flex-none rounded-full border-[1.5px] border-outline" aria-hidden="true"></span>{/if}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class={['leading-5 font-semibold', row.done && 'text-muted']}>{t.firstSteps.rows[row.key].name}</span>
    <span class="text-13 text-muted">{row.said}</span>
  </span>
{/snippet}

{#if done < rows.length}
  <section class="flex flex-none flex-col gap-1.5 rounded-3xl surface p-5" aria-labelledby="first-steps">
    <div class="flex items-center gap-1.5">
      <h2 class="min-w-0 flex-1 text-16 font-semibold" id="first-steps">{t.firstSteps.title}</h2>
      <span class="text-13 text-muted tabular-nums">{t.firstSteps.count(done, rows.length)}</span>
      <IconButton icon="x" label={t.firstSteps.close} size={44} iconSize={16} onclick={onclose} />
    </div>
    <ul class="flex flex-col gap-1.5">
      {#each rows as row (row.key)}
        <li>
          {#if row.done}
            <div class="flex min-h-14 items-center gap-3">{@render words(row)}</div>
          {:else}
            <a class="flex min-h-14 items-center gap-3" href={row.href}>{@render words(row)}<Icon name={more.chevronRight} class="text-muted" /></a>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}
