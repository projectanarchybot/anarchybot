<script lang="ts">
  import { untrack } from 'svelte'
  import type { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { PersonUse } from '../lib/protocol'
  import Dialog from '../ui/Dialog.svelte'

  type Props = { sending: Asking; people: PersonUse[]; onclose: () => void; onsave: (limits: { id: string; limitUsd?: number }[]) => void }
  let { sending, people, onclose, onsave }: Props = $props()

  /** As typed, empty for none. */
  let typed = $state(untrack(() => people.map((one) => one.limitUsd?.toString() ?? '')))

  function submit() {
    const limits = people.map((one, index) => ({ one, limitUsd: typed[index] ? Number(typed[index]) : undefined }))
    onsave(limits.filter(({ one, limitUsd }) => one.limitUsd !== limitUsd).map(({ one, limitUsd }) => ({ id: one.id, limitUsd })))
  }
</script>

<Dialog title={t.usagePage.byPerson.title} submitLabel={t.form.save} width={440} {sending} {onclose} onsubmit={submit}>
  <div class="flex flex-col gap-3">
    {#each people as one, index (one.id)}
      <label class="flex items-center gap-3">
        <span class="min-w-0 flex-1 truncate font-medium">{one.name}</span>
        <input class="control h-12 w-32 flex-none max-mid:text-16" type="number" min="0.01" step="0.01" inputmode="decimal" aria-label={t.usagePage.byPerson.amount(one.name)} placeholder={t.usagePage.byPerson.none} bind:value={() => typed[index], (value) => (typed[index] = value === null ? '' : String(value ?? ''))} />
      </label>
    {/each}
  </div>
</Dialog>
