<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf, fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Checkup, ServerHealth } from '../lib/protocol'
  import ItemRow from '../settings/ItemRow.svelte'
  import SwitchRow from '../settings/general/SwitchRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { server: ServerHealth; onchange: (found: Checkup) => void; oncheck: () => Promise<unknown> }
  let { server, onchange, oncheck }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.care.checkup.server)

  /** The address being written. */
  let draft = $state<string>()
  /** The key of the numbers, shown this once. */
  let made = $state.raw<{ key: string; address: string }>()

  const when = (at: number) => `${dayOf(at, now()).toLowerCase()}, ${timeOfDay(at)}`
  const share = ([first, all]: [number, number]) => words.of(fileSize(first), fileSize(all))
  const facts = $derived(
    [
      [words.since, when(server.since)],
      [words.room, server.room && share(server.room)],
      [words.memory, server.memory && share(server.memory)],
      [words.working, String(server.working)],
      [words.copy, server.copyAt === undefined ? words.never : when(server.copyAt)],
      [words.fall, server.fall ? words.fromTo(when(server.fall.from), when(server.fall.to)) : words.none],
    ].filter((fact): fact is [string, string] => fact[1] !== undefined),
  )
  const awayDetail = $derived(server.away === undefined ? words.off : server.unanswered ? words.unanswered(server.away) : server.away)

  async function save() {
    const address = draft?.trim()
    const saved = await asking.run(async () => onchange(await app.ask({ type: 'setAwayAddress', ...(address && { address }) })))
    if (saved) draft = undefined
  }

  function figures(on: boolean) {
    void asking.run(async () => {
      const { key, address } = await app.ask({ type: 'setFigures', on })
      if (key !== undefined) made = { key, address }
      await oncheck()
    })
  }
</script>

<dl class="flex flex-col gap-1.5">
  {#each facts as [name, value] (name)}
    <div class="flex gap-2">
      <dt class="flex-1">{name}</dt>
      <dd class="text-right font-medium tabular-nums">{value}</dd>
    </div>
  {/each}
</dl>
{#if asking.failure && draft === undefined}<Alert>{asking.failure}</Alert>{/if}
<ul class="flex flex-col gap-3">
  <ItemRow title={words.away} detail={awayDetail} wrong={server.unanswered} wrap>
    {#snippet end()}
      <Button class="h-11 px-4" aria-label={words.changeAway} onclick={() => (draft = server.away ?? '')}>{words.change}</Button>
    {/snippet}
  </ItemRow>
  <SwitchRow title={words.figures} help={words.figuresHelp} on={server.figures} set={figures} />
</ul>

{#if draft !== undefined}
  <Dialog title={words.away} submitLabel={t.form.save} busy={asking.busy} onclose={() => (draft = undefined)} onsubmit={() => void save()}>
    <div class="flex flex-col gap-4">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      <Field label={words.address} help={words.awayHelp}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" type="url" autocomplete="off" placeholder="https://" {...field} bind:value={draft} />
        {/snippet}
      </Field>
    </div>
  </Dialog>
{/if}

{#if made}
  <Window title={words.figures} onclose={() => (made = undefined)}>
    <p>{t.care.apps.made}</p>
    <div class="flex flex-col gap-1">
      <p class="font-medium">{t.care.apps.key}</p>
      <Command command={made.key} label={t.care.apps.copyKey} />
    </div>
    <div class="flex flex-col gap-1">
      <p class="font-medium">{t.care.apps.address}</p>
      <Command command={made.address} label={t.care.apps.copyAddress} />
    </div>
    {#snippet actions()}
      <Button look="strong" onclick={() => (made = undefined)}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
