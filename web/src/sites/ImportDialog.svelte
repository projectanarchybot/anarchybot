<script lang="ts">
  import { untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Brought } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import { isBank } from './csv'
  import { kept } from './kept.svelte'

  type Props = { found: Brought[]; onclose: () => void }
  let { found, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const chosen = new SvelteSet(untrack(() => found.filter((one) => !isBank(one.site))))
  let search = $state('')
  const shown = $derived.by(() => {
    const words = search.trim().toLowerCase()
    return words ? found.filter((one) => `${one.site} ${one.user}`.toLowerCase().includes(words)) : found
  })

  async function bring() {
    if (chosen.size === 0) return
    if (await asking.run(() => kept.change(app, { type: 'importSitePasswords', entries: [...chosen] }))) onclose()
  }
</script>

<Dialog title={t.sites.which} submitLabel={t.sites.bringSome(chosen.size)} width={420} busy={asking.busy} {onclose} onsubmit={() => void bring()}>
  <div class="flex flex-col gap-3">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <label class="relative flex">
      <span class="pointer-events-none absolute inset-y-0 left-4 flex items-center text-muted"><Icon name="search" size={16} /></span>
      <input
        class="control h-12 pl-11 max-mid:text-16"
        type="search"
        aria-label={t.sites.searchAll(found.length)}
        placeholder={t.sites.searchAll(found.length)}
        bind:value={search}
      />
    </label>
    <ul>
      {#each shown as one (one)}
        <li>
          <label class="flex min-h-13 cursor-pointer items-center gap-3">
            <input
              type="checkbox"
              class="size-5.5 flex-none accent-blue"
              checked={chosen.has(one)}
              onchange={(event) => (event.currentTarget.checked ? chosen.add(one) : chosen.delete(one))}
            />
            <span class="flex min-w-0 flex-col">
              <span class="truncate leading-5 font-medium">{one.site}</span>
              <span class="truncate text-13 leading-[18px] text-muted">{isBank(one.site) ? t.sites.bank : one.user}</span>
            </span>
          </label>
        </li>
      {/each}
    </ul>
    <p class="text-13 leading-[19px] text-muted">{t.sites.onlyChosen}</p>
  </div>
</Dialog>

<style>
  /* A browser may hand over thousands: the ones out of sight are not laid out. */
  li {
    content-visibility: auto;
    contain-intrinsic-block-size: auto 52px;
  }
</style>
