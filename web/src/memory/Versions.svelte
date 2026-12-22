<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { MemoryPage } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { changedBy } from '../lib/author'
  import Difference from '../ui/Difference.svelte'

  type Props = { page: MemoryPage; onclose: () => void }
  let { page, onclose }: Props = $props()

  const app = useApp()
  const restoring = new Asking()
  const titleId = $props.id()

  const versions = latest(() => {
    const id = page.id
    return () => app.ask({ type: 'memoryVersions', id })
  })
  let chosen = $state<number>()
  const shown = $derived(versions.value?.find((one) => one.version === chosen) ?? versions.value?.[0])

  async function restore(version: number) {
    if (await restoring.run(() => app.ask({ type: 'restoreMemoryVersion', id: page.id, version }))) onclose()
  }
</script>

<Modal labelledby={titleId} width={640} {onclose}>
  <!-- Only the difference scrolls, so that the way to restore stays in sight. The dialog sits high enough to leave this much below it. -->
  <div class="flex max-h-[min(70dvh,640px)] min-h-0 flex-col gap-4 p-5">
    <div class="flex items-center gap-3">
      <h2 class="flex-1 text-18 font-semibold" id={titleId}>{t.memoryPage.versions}</h2>
      <IconButton icon="x" label={t.close} onclick={onclose} />
    </div>
    {#if versions.failure}<Alert>{versions.failure}</Alert>{/if}
    {#if restoring.failure}<Alert>{restoring.failure}</Alert>{/if}
    {#if versions.value?.length === 0}<p class="text-muted">{t.memoryPage.noVersions}</p>{/if}
    {#if shown}
      <ul class="flex max-h-44 flex-none flex-col gap-0.5 overflow-y-auto">
        {#each versions.value as one (one.version)}
          <li>
            <button
              type="button"
              class={['flex w-full items-baseline gap-3 rounded-2xl px-3 py-2 text-left', one.version === shown.version ? 'bg-field' : 'hover:bg-field/60']}
              aria-pressed={one.version === shown.version}
              onclick={() => (chosen = one.version)}
            >
              <span class="font-medium">{t.memoryPage.version(one.version)}</span>
              <span class="min-w-0 flex-1 truncate text-13 text-muted">{t.memoryPage.changedBy(...changedBy(app, one.agentId, one.at, now()))}</span>
            </button>
          </li>
        {/each}
      </ul>
      <div class="min-h-0 overflow-y-auto rounded-2xl">
        <Difference before={page.text} after={shown.text} label={t.memoryPage.versionChange} />
      </div>
      {#if app.participates}
        <Button look="strong" class="h-10 flex-none self-end px-4.5" aria-busy={restoring.busy} onclick={() => void restore(shown.version)}>
          {t.memoryPage.restore}
        </Button>
      {/if}
    {/if}
  </div>
</Modal>
