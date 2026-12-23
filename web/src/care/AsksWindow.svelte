<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { writtenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AppAsk, AppKey } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { key: AppKey; onremove: () => void; onclose: () => void }
  let { key, onremove, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let asks = $state.raw<AppAsk[]>()

  onMount(() => void asking.run(async () => ({ asks } = await app.ask({ type: 'appAsks', id: key.id }))))

  function detail({ refused, bot, tookMs }: AppAsk): string {
    if (refused) return t.care.apps.refused
    const took = tookMs === undefined ? t.care.apps.working : t.care.apps.took(tookMs)
    return bot === undefined ? took : `${app.agent(bot).name}, ${took}`
  }
</script>

{#snippet words(ask: AppAsk)}
  <span class="line-clamp-2 block leading-5 font-semibold">{ask.text}</span>
  <span class="block text-13 leading-[18px] text-muted">{detail(ask)}</span>
{/snippet}

<Window title={key.name} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !asks}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if asks.length === 0}
    <p class="text-13 text-muted">{t.care.apps.nothing}</p>
  {:else}
    <ul class="flex flex-col gap-1">
      {#each asks as ask (ask.number)}
        <li class="flex min-h-13 items-center gap-3">
          <time class="flex-none text-13 text-muted tabular-nums">{writtenAt(ask.at, now(), true)}</time>
          {#if ask.conversationId === undefined}
            <span class="min-w-0 flex-1 wrap-anywhere">{@render words(ask)}</span>
          {:else}
            <a class="min-w-0 flex-1 rounded-lg wrap-anywhere" href={conversationHref(ask.conversationId)} onclick={onclose}>{@render words(ask)}</a>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#snippet actions()}
    <Button look="danger" class="mr-auto h-10 px-4.5" onclick={onremove}>{t.care.apps.remove}</Button>
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
  {/snippet}
</Window>
