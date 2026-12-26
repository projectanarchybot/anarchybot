<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { list } from '../lib/format'
  import { seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Tell, TellCall } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ItemRow from '../settings/ItemRow.svelte'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import TellDialog from './TellDialog.svelte'

  /** Telling another system when something of the person ends, and the last times it was told. */
  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.tell)

  let tell = $state.raw<Tell>()
  let editing = $state(false)

  void asking.run(async () => (tell = await app.ask({ type: 'tell' })))

  const chosen = ({ routines, flows, requests }: NonNullable<Tell['telling']>) =>
    list([routines && words.of.routines, flows && words.of.flows, requests && words.of.requests].filter((one) => one !== false))

  const told = (call: TellCall) => `${words.results[call.result]} · ${words.states[call.state]} · ${seenAt(call.at, now())}`

  const again = (id: string) => asking.run(async () => (tell = await app.ask({ type: 'sendTellAgain', id })))
</script>

{#snippet setUp()}
  <Button class="h-9 px-3.5 max-mid:h-11" onclick={() => (editing = true)}>{words.setUp}</Button>
{/snippet}

<SettingsCard group="sistema">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if tell && !tell.telling}
    <p class="text-13 text-muted">{words.help}</p>
    <div class="self-start">{@render setUp()}</div>
  {:else if tell?.telling}
    <ul>
      <ItemRow title={words.to(tell.telling.host)} detail={chosen(tell.telling)} wrap end={setUp} />
    </ul>
    <h3 class="text-13 font-semibold">{words.calls}</h3>
    {#if tell.calls.length === 0}
      <p class="text-13 text-muted">{words.none}</p>
    {:else}
      <ul class="flex max-h-80 flex-col gap-2 overflow-y-auto">
        {#each tell.calls as call (call.id)}
          <ItemRow title={`${words.kinds[call.kind]}: ${call.name}`} detail={told(call)} wrong={call.state === 'failed'} wrap>
            {#snippet end()}
              {#if call.state !== 'waiting'}
                <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${words.again}: ${call.name}`} onclick={() => void again(call.id)}>{words.again}</Button>
              {/if}
            {/snippet}
          </ItemRow>
        {/each}
      </ul>
    {/if}
  {/if}
</SettingsCard>

{#if editing && tell}
  <TellDialog telling={tell.telling} ontold={(next) => (tell = next)} onclose={() => (editing = false)} />
{/if}
