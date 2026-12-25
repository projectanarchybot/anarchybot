<script lang="ts">
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import ServiceMark from './ServiceMark.svelte'
  import { shortOf, type Service, type Standing } from './services'
  import { s } from './words'

  /** One service, as a tile of a shelf or a line of the whole list, opening its page. */
  type Props = { service: Service; standing: Standing; look: 'tile' | 'row'; onopen: (service: Service) => void }
  let { service, standing, look, onopen }: Props = $props()
</script>

{#snippet mark()}
  {#if standing === 'linked'}
    <span class="flex items-center gap-[5px] text-13 font-medium text-green-ink"><Icon name="check" size={16} />{s.isLinked}</span>
  {:else if standing === 'unfinished' || standing === 'ended'}
    <span class={['flex h-9 items-center rounded-full border border-outline px-3.5 font-medium', standing === 'ended' && 'text-red-ink']}>{s.enter}</span>
  {:else if look === 'row'}
    <Icon name={more.chevronRight} class="text-muted" />
  {/if}
{/snippet}

<li class="min-w-0">
  <button
    type="button"
    class={[
      'flex w-full border border-line bg-card text-left',
      look === 'tile' ? 'h-full min-h-31.5 flex-col gap-2.5 rounded-[22px] p-3.5' : 'min-h-17 items-center gap-3 rounded-[20px] px-3',
    ]}
    onclick={() => onopen(service)}
  >
    {#if look === 'tile'}
      <span class="flex w-full items-start justify-between gap-2"><ServiceMark {service} />{@render mark()}</span>
    {:else}
      <ServiceMark {service} />
    {/if}
    <span class={['flex min-w-0 flex-col', look === 'row' && 'flex-1']}>
      <span class="truncate font-semibold">{service.name}</span>
      <span class="truncate text-13 text-muted">{shortOf(service)}</span>
    </span>
    {#if look === 'row'}{@render mark()}{/if}
  </button>
</li>
