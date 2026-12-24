<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { UsageSignal } from '../../lib/protocol'
  import { SYSTEMS } from '../../preparing/server.svelte'
  import Button from '../../ui/Button.svelte'
  import DialogHeader from '../../ui/DialogHeader.svelte'
  import Icon from '../../ui/Icon.svelte'
  import Modal from '../../ui/Modal.svelte'

  /** The values of the next signal, as the server tells them. */
  type Props = { next: UsageSignal; onclose: () => void }
  let { next, onclose }: Props = $props()

  const titleId = $props.id()
  const words = $derived(t.usageMap)
  const systems = { ...SYSTEMS, docker: 'Docker' }
  const goes = $derived<[string, string][]>([
    [words.version, next.version],
    [words.system, systems[next.system]],
    ...(['day', 'week', 'month', 'ever'] as const).map((span): [string, string] => [words.first[span], next.first[span] ? t.general.yes : t.general.no]),
  ])
</script>

<Modal labelledby={titleId} {onclose}>
  <DialogHeader title={words.title} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto px-6 pb-5 max-mid:px-5">
    <p class="font-medium">{words.daily}</p>
    <dl class="flex flex-col">
      {#each goes as [name, value] (name)}
        <div class="flex min-h-9 items-center gap-2.5">
          <dt class="min-w-0 flex-1 text-muted">{name}</dt>
          <dd class="font-medium">{value}</dd>
        </div>
      {/each}
    </dl>
    <p class="text-13 leading-[19px] text-muted">{words.country}</p>
    <ul class="flex flex-col gap-0.5" aria-label={words.neverLabel}>
      {#each words.never as never (never)}
        <li class="flex min-h-8 items-center gap-2.5">
          <Icon name="x" size={16} class="text-muted" />
          <span class="min-w-0 flex-1 leading-5">{never}</span>
        </li>
      {/each}
    </ul>
  </div>
  <footer class="flex flex-none justify-end border-t border-line px-6 py-4 max-mid:px-5">
    <Button look="strong" class="h-11 px-4.5" onclick={onclose}>{t.close}</Button>
  </footer>
</Modal>
