<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, Retiring } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import Ask from './Ask.svelte'
  import BotRow from './BotRow.svelte'

  type Props = { agent: Agent; onclose: () => void; onretired: () => void }
  let { agent, onclose, onretired }: Props = $props()

  const app = useApp()
  const group = $props.id()
  let retiring = $state.raw<Retiring>()
  /** Empty for nobody. */
  let heir = $state('')
  let failure = $state<string>()

  $effect(() => {
    app.ask({ type: 'retiring', agentId: agent.id }).then(
      (told) => {
        retiring = told
        heir = told.heirs[0]?.agentId ?? ''
      },
      (error: unknown) => (failure = why(error)),
    )
  })

  const lacks = $derived(retiring?.heirs.find((one) => one.agentId === heir)?.lacks ?? [])

  async function retire() {
    if (!retiring) return
    try {
      await app.ask({ type: 'retire', agentId: agent.id, heir: heir || undefined })
      onretired()
    } catch (error) {
      failure = why(error)
    }
  }
</script>

{#snippet choice(value: string)}
  <input type="radio" class="absolute inset-0 cursor-pointer appearance-none rounded-[18px]" name={group} {value} bind:group={heir} />
  {#if heir === value}<Icon name="check" size={20} class="text-blue-ink" />{/if}
{/snippet}

<Ask title={t.teamCare.retireTitle(agent.name)} confirmLabel={t.teamCare.retire} onconfirm={() => void retire()} {onclose} {failure}>
  {#if retiring}
    <p class="text-15 leading-[22px] text-muted">{t.teamCare.keepsTalk(retiring.routines)}</p>
    <div class="flex flex-col gap-3" role="radiogroup" aria-label={t.teamCare.heir}>
      {#each retiring.heirs as one (one.agentId)}
        {const bot = $derived(app.agent(one.agentId))}
        <BotRow as="label" title={bot.name} detail={bot.role} class="relative">
          {#snippet lead()}<Bot agent={bot} size={36} state="resting" still />{/snippet}
          {#snippet end()}{@render choice(one.agentId)}{/snippet}
        </BotRow>
      {/each}
      <BotRow as="label" title={t.teamCare.nobody} detail={t.teamCare.nobodyDetail} class="relative">
        {#snippet lead()}<span class="flex size-9 flex-none items-center justify-center"><Icon name="x" size={20} /></span>{/snippet}
        {#snippet end()}{@render choice('')}{/snippet}
      </BotRow>
    </div>
    {#if lacks.length > 0}
      <p class="text-13 leading-[19px] text-muted" role="status">
        {t.teamCare.lacks(app.agent(heir).name, lacks.map((one) => t.teamCare.lack[one]).join(', '))}
      </p>
    {/if}
  {/if}
</Ask>
