<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { type AccountServer, type Copies, Refusal } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** Which of the servers of the account keeps the copies: by its name, and nothing is typed. */
  type Props = { onclose: () => void; onset: (copies: Copies) => void; onbucket?: () => void }
  let { onclose, onset, onbucket }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let servers = $state.raw<AccountServer[]>()
  let chosen = $state('')

  onMount(
    () =>
      void asking.run(async () => {
        const told = await app.ask({ type: 'accountServers' })
        servers = told.servers
        chosen = (told.servers.find((server) => server.online) ?? told.servers[0])?.name ?? ''
      }),
  )

  async function save() {
    let refused: Refusal['reason'] | undefined
    await asking.run(async () => {
      try {
        onset(await app.ask({ type: 'copyToServer', server: chosen }))
      } catch (error) {
        if (error instanceof Refusal) refused = error.reason
        throw error
      }
    })
    // What the person can do about it differs from what these words say elsewhere.
    if (refused === 'busy') asking.failure = t.elsewhere.busyThere
    if (refused === 'invalid') asking.failure = t.elsewhere.notSame
  }
</script>

<Dialog title={t.elsewhere.title} submitLabel={chosen ? t.form.save : undefined} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if servers?.length === 0}
      <p>{t.servers.noneToMove}</p>
    {:else if servers}
      <Field label={t.elsewhere.server}>
        {#snippet children(field)}
          <Select class="w-full" value={chosen} onchoose={(name) => (chosen = name)} {...field}>
            {#each servers! as server (server.name)}
              <option value={server.name}>{server.label}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
    {:else if asking.busy}
      <Spinner label={t.settingsPage.loading} />
    {/if}
    {#if onbucket}
      <Button look="quiet" class="h-10 self-start px-2.5 max-mid:h-11" onclick={onbucket}>{t.elsewhere.bucket}</Button>
    {/if}
  </div>
</Dialog>
