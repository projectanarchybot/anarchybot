<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { type Copies, Refusal, type StorageService } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Select from '../ui/Select.svelte'

  /** The ones the program knows by name, and what the address of each has in it. */
  const SERVICES: { id: StorageService; name: string; host: string }[] = [
    { id: 'amazon', name: 'Amazon S3', host: '.amazonaws.com' },
    { id: 'backblaze', name: 'Backblaze B2', host: '.backblazeb2.com' },
    { id: 'wasabi', name: 'Wasabi', host: '.wasabisys.com' },
  ]

  /**
   * A bucket of a service outside. The service is picked by its name and its two keys pasted; only
   * the advanced mode types an address.
   */
  type Props = { copies: Copies; onclose: () => void; onset: (copies: Copies) => void }
  let { copies, onclose, onset }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Whether what is kept is of a bucket, which its keys stay with. */
  const same = $derived(copies.address !== '' && copies.kind === 'bucket')
  // Filled once, from what was kept when the window opened.
  // svelte-ignore state_referenced_locally
  let address = $state(copies.kind === 'bucket' ? copies.address : '')
  // svelte-ignore state_referenced_locally
  let region = $state(copies.region ?? '')
  // svelte-ignore state_referenced_locally
  let accessKey = $state(copies.accessKey ?? '')
  let secret = $state('')
  // svelte-ignore state_referenced_locally
  let service = $state(SERVICES.find((one) => copies.address.includes(one.host))?.id ?? 'amazon')
  /** A new key to lock the copies with, shown to be kept. */
  let lockedWith = $state<string>()
  let kept = $state(false)

  async function newKey() {
    kept = false
    await asking.run(async () => (lockedWith = (await app.ask({ type: 'copyKey' })).key))
  }

  // The first time there is none kept yet, and the one agreed between servers was never shown.
  // svelte-ignore state_referenced_locally
  if (copies.address === '' || copies.server) void newKey()

  async function save() {
    if (lockedWith !== undefined && !kept) {
      asking.failure = t.elsewhere.keepFirst
      return
    }
    const place = app.advanced ? { address: address.trim(), region: region.trim() } : { service }
    let refused = false
    await asking.run(async () => {
      try {
        onset(
          await app.ask({
            type: 'setCopies',
            ...place,
            accessKey: accessKey.trim(),
            ...(secret !== '' && { secret }),
            ...(lockedWith !== undefined && { lockedWith }),
          }),
        )
      } catch (error) {
        refused = error instanceof Refusal && error.reason === 'invalid'
        throw error
      }
    })
    // Said elsewhere of a name or a time, which nothing here is.
    if (refused && !app.advanced) asking.failure = t.elsewhere.keysRefused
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
    {#if app.advanced}
      {@render typed(t.elsewhere.address, () => address, (value) => (address = value), 'https://exemplo.com/copias')}
      {@render typed(t.elsewhere.region, () => region, (value) => (region = value), 'us-east-1')}
    {:else}
      <Field label={t.elsewhere.service}>
        {#snippet children(field)}
          <Select class="w-full" value={service} onchoose={(id) => (service = id as StorageService)} {...field}>
            {#each SERVICES as one (one.id)}
              <option value={one.id}>{one.name}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
    {@render typed(t.elsewhere.accessKey, () => accessKey, (value) => (accessKey = value))}
    <Field label={t.elsewhere.secretKey} help={same && app.advanced ? t.elsewhere.emptyKeeps : undefined}>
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
