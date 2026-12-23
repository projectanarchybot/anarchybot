<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { ServerState } from './server.svelte'
  import Frame from './Frame.svelte'
  import ServerCard from './ServerCard.svelte'

  type Props = {
    server: ServerState
    /** From 0 to 4 for the five, and 5 for the server ready. */
    step: number
    title: string
    note: string
    failure?: string
    children: Snippet
    next: { label?: string; run: () => void; disabled?: boolean; busy?: boolean }
    extra?: Snippet
    end?: Snippet
    back?: boolean
    stacked?: boolean
  }
  let { server, step, title, note, failure, children, next, extra, end, back = true, stacked }: Props = $props()

  const words = $derived(t.preparing)
  const where = $derived(step === 5 ? words.ready : narrow.current ? words.step(step + 1) : words.serverStep(step + 1))
</script>

<!-- One of the steps of preparing the server, with the card of what is already done beside it. -->
<Frame
  {where}
  lit={step + 1}
  {title}
  {note}
  failure={failure ?? server.moving.failure ?? server.looking.failure}
  back={back && step > 0 ? () => void server.go(step - 1) : undefined}
  next={{ ...next, label: next.label ?? words.next, busy: next.busy || server.moving.busy }}
  {extra}
  {end}
  {stacked}
  {children}
>
  {#snippet aside()}<ServerCard {server} {step} />{/snippet}
</Frame>
