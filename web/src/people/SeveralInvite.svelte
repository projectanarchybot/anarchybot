<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { dateOf } from '../lib/page-format'
  import type { Invitation, People, Role } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import RoleOptions from './RoleOptions.svelte'

  /** The server takes a link that ends within ninety days. */
  const DAY_MS = 86_400_000

  type Props = {
    invitations: Invitation[]
    /** Asks who is in again, and says who is. */
    reload: () => Promise<People>
    /** Whoever opens the link waits for a yes. */
    asks: boolean
  }
  let { invitations, reload, asks }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** Only secure pages may write to the clipboard. */
  const canCopy = 'clipboard' in navigator

  let places = $state(5)
  let day = $state(dateOf(now() + 7 * DAY_MS))
  let role = $state<Role>('viewer')
  /** Told once: only the hash of it is kept. */
  let made = $state<{ link: string; id?: string }>()
  let copied = $state(false)

  async function create() {
    const before = new Set(invitations.map((one) => one.id))
    const endsAt = new Date(`${day}T23:59:59`).getTime()
    await asking.run(async () => {
      const link = await app.ask({ type: 'invite', label: '', role, places, endsAt, asks })
      const report = await reload()
      made = { link, id: report.invitations.find((one) => !before.has(one.id))?.id }
      copied = false
    })
  }

  async function turnOff(id: string) {
    await asking.run(async () => {
      await app.ask({ type: 'removeInvite', id })
      await reload()
      made = undefined
    })
  }

  async function copy(link: string) {
    await navigator.clipboard.writeText(link)
    copied = true
  }
</script>

<form
  class="flex flex-col gap-3"
  onsubmit={(event) => {
    event.preventDefault()
    void create()
  }}
>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="grid grid-cols-2 gap-2.5">
    <Field label={t.people.places}>
      {#snippet children(field)}
        <input type="number" class="control h-12 max-mid:text-16" min="2" max="50" required {...field} bind:value={places} />
      {/snippet}
    </Field>
    <Field label={t.people.until}>
      {#snippet children(field)}
        <input type="date" class="control h-12 max-mid:text-16" min={dateOf(now())} max={dateOf(now() + 89 * DAY_MS)} required {...field} bind:value={day} />
      {/snippet}
    </Field>
  </div>
  <Field label={t.people.enterAs}>
    {#snippet children(field)}
      <Select {...field} class="w-full [&>select]:w-full" value={role} onchoose={(chosen) => (role = chosen as Role)}>
        <RoleOptions />
      </Select>
    {/snippet}
  </Field>
  <p class="text-13 text-muted">{t.people.severalHelp}</p>
  <div role="status" class="flex flex-col gap-3 empty:hidden">
    {#if made}
      <Command command={made.link} label={t.people.copyLink} />
      <div class="flex flex-wrap items-center justify-between gap-2">
        {#if made.id}
          {const id = $derived(made.id!)}
          <Button look="danger" class="h-11 px-4.5" onclick={() => void turnOff(id)}>{t.people.turnOff}</Button>
        {/if}
        {#if canCopy}
          {const link = $derived(made.link)}
          <Button look="strong" class="ml-auto h-11 px-4.5" onclick={() => void copy(link)}>{copied ? t.copied : t.people.copy}</Button>
        {/if}
      </div>
    {/if}
  </div>
  {#if !made}
    <Button look="strong" type="submit" class="h-12 self-end px-4.5" aria-busy={asking.busy}>{t.people.createLink}</Button>
  {/if}
</form>
