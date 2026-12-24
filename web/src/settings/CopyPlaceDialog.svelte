<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Copies, CopyKind } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'

  type Props = { kind: CopyKind; copies: Copies; onclose: () => void; onset: (copies: Copies) => void }
  let { kind, copies, onclose, onset }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Whether what is kept is of this kind of place, which its keys stay with. */
  const same = $derived(copies.address !== '' && copies.kind === kind)
  // Filled once, from what was kept when the window opened.
  // svelte-ignore state_referenced_locally
  let address = $state(copies.kind === kind ? copies.address : '')
  // svelte-ignore state_referenced_locally
  let region = $state(copies.kind === kind ? (copies.region ?? '') : '')
  // svelte-ignore state_referenced_locally
  let accessKey = $state(copies.kind === kind ? (copies.accessKey ?? '') : '')
  let secret = $state('')
  /** A new key to lock the copies with, shown to be kept. */
  let lockedWith = $state<string>()
  let kept = $state(false)

  async function newKey() {
    kept = false
    await asking.run(async () => (lockedWith = (await app.ask({ type: 'copyKey' })).key))
  }

  // The first time there is none kept yet.
  // svelte-ignore state_referenced_locally
  if (copies.address === '') void newKey()

  async function save() {
    if (lockedWith !== undefined && !kept) {
      asking.failure = t.elsewhere.keepFirst
      return
    }
    await asking.run(async () =>
      onset(
        await app.ask({
          type: 'setCopies',
          kind,
          address: address.trim(),
          ...(kind === 'bucket' && { region: region.trim(), accessKey: accessKey.trim() }),
          ...(secret !== '' && { secret }),
          ...(lockedWith !== undefined && { lockedWith }),
        }),
      ),
    )
  }
</script>

{#snippet typed(label: string, value: () => string, set: (value: string) => void, placeholder = '')}
  <Field {label}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocapitalize="off" spellcheck="false" {placeholder} {...field} bind:value={value, set} />
    {/snippet}
  </Field>
{/snippet}

<Dialog title={t.elsewhere.title} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {@render typed(t.elsewhere.address, () => address, (value) => (address = value), kind === 'bucket' ? 'https://exemplo.com/copias' : 'https://exemplo.com')}
    {#if kind === 'bucket'}
      {@render typed(t.elsewhere.region, () => region, (value) => (region = value), 'us-east-1')}
      {@render typed(t.elsewhere.accessKey, () => accessKey, (value) => (accessKey = value))}
    {/if}
    <Field label={kind === 'bucket' ? t.elsewhere.secretKey : t.elsewhere.serverKey} help={same ? t.elsewhere.emptyKeeps : undefined}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={secret} />
      {/snippet}
    </Field>
    {#if lockedWith !== undefined}
      <div class="flex flex-col gap-2">
        <p class="font-medium">{t.elsewhere.lockKey}</p>
        <p class="text-13 text-muted">{t.elsewhere.lockHelp}</p>
        <Command command={lockedWith} label={t.care.apps.copyKey} />
        <CheckRow name={t.elsewhere.kept} bind:checked={kept} />
      </div>
    {:else}
      <Button look="quiet" class="h-10 self-start px-2.5 max-mid:h-11" onclick={() => void newKey()}>{t.elsewhere.newKey}</Button>
    {/if}
  </div>
</Dialog>
