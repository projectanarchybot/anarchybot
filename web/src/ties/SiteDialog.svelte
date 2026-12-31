<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { everyItem } from '../lib/everyItem'
  import { t } from '../lib/page-texts'
  import type { Item, SiteDesk } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { siteCode } from './siteCode'

  /** A bot at the site of the person: off until they turn it on. */
  let { agentId, name, onclose }: { agentId: string; name: string; onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.site)

  let told = $state.raw<SiteDesk>()
  let documents = $state.raw<Item[]>([])
  let live = $state(false)
  let site = $state('')
  let chosen = $state('')
  let daily = $state<number | null>(1)

  function shown(desk: SiteDesk) {
    told = desk
    if (!desk.desk) return
    ;({ live, site, dailyUsd: daily } = desk.desk)
    chosen = desk.desk.document ?? ''
  }

  void asking.run(async () => {
    const [desk, items] = await Promise.all([app.ask({ type: 'siteDesk', agentId }), everyItem(app, { kind: 'document' })])
    documents = items
    shown(desk)
  })

  async function save() {
    // The first save makes the code, which is then there to be copied.
    const had = !!told?.window
    const saved = await asking.run(async () =>
      shown(await app.ask({ type: 'putSiteDesk', agentId, live, site, document: chosen || undefined, dailyUsd: daily ?? 0 })),
    )
    if (saved && (had || !told?.window)) onclose()
  }
</script>

<Dialog title={words.title} submitLabel={told ? t.form.save : undefined} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if told}
      {#if !told.able}<Alert>{words.unable}</Alert>{/if}
      <SwitchLine name={words.on} help={words.onHelp(name)} disabled={!told.able && !live} get={() => live} set={(on) => (live = on)} />
      <Field label={words.site}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" required placeholder={words.sitePlaceholder} {...field} bind:value={site} />
        {/snippet}
      </Field>
      <Field label={words.uses(name)} help={words.usesHelp} helpBelow>
        {#snippet children(field)}
          <Select {...field} value={chosen} onchoose={(one) => (chosen = one)}>
            <option value="">{words.nothing}</option>
            {#each documents as item (item.id)}
              <option value={item.id}>{item.title}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
      <Field label={words.daily}>
        {#snippet children(field)}
          <span class="flex items-center gap-2">
            <span class="font-medium" aria-hidden="true">US$</span>
            <input class="control h-12 tabular-nums max-mid:text-16" type="number" min="0.05" max="100" step="any" inputmode="decimal" required {...field} bind:value={daily} />
          </span>
        {/snippet}
      </Field>
      {#if told.window}
        <CopyButton spelled text={siteCode(told.window, words.open(name), name, t.close)} label={words.copy} />
      {:else if told.desk}
        <p class="text-13 text-muted">{words.outside}</p>
      {/if}
    {:else if asking.busy}
      <div class="flex justify-center text-muted"><Spinner label={t.settingsPage.loading} /></div>
    {/if}
  </div>
</Dialog>
