<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Tell } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyField from '../ui/CopyField.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** Where another system is told of what ends, and of what. */
  type Props = { telling: Tell['telling']; ontold: (tell: Tell) => void; onclose: () => void }
  let { telling, ontold, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ties.tell)
  const KINDS = ['routines', 'flows', 'requests'] as const

  let link = $state('')
  // Only what the dialog opened with is edited.
  // svelte-ignore state_referenced_locally
  const of = $state({ routines: telling?.routines ?? true, flows: telling?.flows ?? true, requests: telling?.requests ?? true })
  /** The key that signs the calls, shown the one time it comes. */
  let key = $state<string>()

  async function put(newKey: boolean) {
    const saved = await asking.run(async () => {
      const told = await app.ask({ type: 'putTell', link: link.trim() || undefined, ...of, newKey })
      ontold(told)
      key = told.key ?? undefined
      link = ''
    })
    if (saved && !key) onclose()
  }

  const stop = () =>
    asking.run(async () => {
      ontold(await app.ask({ type: 'removeTell' }))
      onclose()
    })
</script>

<Dialog title={words.title} submitLabel={key ? undefined : t.form.save} cancelLabel={key ? t.close : t.cancel} busy={asking.busy} {onclose} onsubmit={() => void put(false)}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if key}
      <Field label={words.key} help={words.keyHelp}>
        {#snippet children(field)}
          <CopyField {...field} value={key!} text={key!} label={t.copy} />
        {/snippet}
      </Field>
    {:else}
      <p class="text-13 text-muted">{words.help}</p>
      <Field label={words.link}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" type="url" autocomplete="off" required={!telling} placeholder={telling ? words.keep : 'https://'} {...field} bind:value={link} />
        {/snippet}
      </Field>
      <div class="flex flex-col">
        {#each KINDS as kind (kind)}
          <SwitchLine name={words.of[kind]} get={() => of[kind]} set={(on) => (of[kind] = on)} />
        {/each}
      </div>
      {#if telling}
        <div class="flex flex-wrap items-center justify-between gap-2">
          <Button look="quiet" class="h-9 px-3 max-mid:h-11" onclick={() => void put(true)}>{words.newKey}</Button>
          <RemoveButton label={words.stop} title={words.stopTitle} text={words.stopText} onremove={() => void stop()} />
        </div>
      {/if}
    {/if}
  </div>
</Dialog>
