<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { PathStep } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import Light from '../ui/Light.svelte'
  import You from '../ui/You.svelte'
  import type { Said } from './flow'
  import { stepName } from './flow'

  /** `row` in the list of a phone, a card on the path otherwise. */
  type Props = { step: PathStep; number: number; said: Said; chosen: boolean; row?: boolean; onchoose: () => void }
  let { step, number, said, chosen, row = false, onchoose }: Props = $props()

  const app = useApp()
  const agent = $derived(step.agentId ? app.agent(step.agentId) : undefined)
  const lit = $derived(said.state === 'working')
</script>

<span class={['relative block rounded-[26px]', lit && 'overflow-hidden p-[1.5px] shadow-[0_6px_22px_#8b72ff47]']}>
  {#if lit}<Light />{/if}
  <button
    type="button"
    class={[
      'relative flex w-full items-center gap-2.5 bg-card p-4 shadow-[0_6px_18px_#00000012]',
      row ? 'min-h-18 flex-row text-left' : 'h-37 flex-col justify-center text-center',
      lit ? 'rounded-[24.5px]' : ['rounded-[26px] border', chosen ? 'border-2 border-blue' : 'border-line'],
    ]}
    aria-pressed={chosen}
    onclick={onchoose}
  >
    {#if agent}
      <Bot {agent} size={row ? 44 : 68} state={said.state} still={!lit} />
    {:else if step.agentId === ''}
      <Icon name="users" size={row ? 44 : 68} />
    {:else}
      <You size={row ? 44 : 68} waiting={said.state === 'waiting'} class="text-15" />
    {/if}
    <span class="flex w-full min-w-0 flex-col">
      <span class="truncate text-15 leading-5 font-semibold">{stepName(step, t.flows.unnamed(number))}</span>
      {#if agent}<span class="sr-only">{agent.name}</span>{/if}
      <span class={['truncate text-13 leading-[18px] font-medium tabular-nums', said.tone]}>{said.text}</span>
    </span>
  </button>
</span>
