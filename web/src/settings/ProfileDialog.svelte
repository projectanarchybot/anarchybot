<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { AccountComputer, AgentColor, BrowserProfile } from '../lib/protocol'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** The colours a profile is told apart by. */
  const COLORS: AgentColor[] = ['blue', 'orange', 'green', 'violet', 'pink']

  type Props = {
    /** Absent for a new one. */
    profile?: BrowserProfile
    onclose: () => void
    onchange: (profiles: BrowserProfile[]) => void
  }
  let { profile, onclose, onchange }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const kept = untrack(() => profile)
  /** The first has every bot that uses no other, and is neither private nor removed. */
  const first = kept?.id === 'first'
  const id = kept?.id ?? crypto.randomUUID()

  let name = $state(kept?.name ?? '')
  let color = $state<AgentColor>(kept?.color ?? 'blue')
  let own = $state(kept?.private ?? false)
  let proxy = $state(kept?.proxy ?? '')
  let user = $state(kept?.proxyUser ?? '')
  let password = $state('')
  let agentIds = $state(kept?.agentIds ?? [])
  let removing = $state(false)
  /** The key of the computer of the account to go out by, or none. */
  let home = $state(kept?.home?.key ?? '')
  let orHere = $state(kept?.home?.orHere ?? false)
  /** Those that lend their internet, and the one chosen before even while it does not. */
  let computers = $state.raw<AccountComputer[]>(kept?.home ? [kept.home] : [])
  // Only the owner chooses: it is their house whose internet it goes out by.
  if (app.owns) {
    void app.ask({ type: 'places' }).then(
      (places) => {
        const lend = places.account?.computers ?? []
        computers = [...lend, ...computers.filter((one) => !lend.some((other) => other.key === one.key))]
      },
      () => {},
    )
  }
  const chosen = $derived(computers.find((one) => one.key === home))

  const title = $derived(kept ? kept.name || t.profiles.first : t.profiles.new)

  async function save() {
    await asking.run(async () => {
      const address = chosen ? '' : proxy.trim()
      onchange(
        await app.ask({
          type: 'putBrowserProfile',
          id,
          name: name.trim(),
          color,
          private: own,
          proxy: address || undefined,
          proxyUser: (address && user.trim()) || undefined,
          password: (address && password) || undefined,
          home: chosen && { key: chosen.key, name: chosen.name, orHere },
          agentIds: first ? [] : agentIds,
        }),
      )
      onclose()
    })
  }

  async function remove() {
    removing = false
    await asking.run(async () => {
      onchange(await app.ask({ type: 'removeBrowserProfile', id }))
      onclose()
    })
  }
</script>

{#snippet removal()}
  <Button look="danger" onclick={() => (removing = true)}>{t.profiles.remove}</Button>
{/snippet}

<Dialog {title} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={() => void save()} aside={kept && !first ? removal : undefined}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.profiles.name}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" maxlength="60" required={!first} placeholder={first ? t.profiles.first : undefined} data-autofocus {...field} bind:value={name} />
      {/snippet}
    </Field>
    <div class="flex flex-col gap-2">
      <span class="font-medium" aria-hidden="true">{t.form.color}</span>
      <ColorPicker bind:color colors={COLORS} />
    </div>
    {#if computers.length > 0}
      <Field label={t.profiles.home}>
        {#snippet children(field)}
          <Select class="w-full" value={home} onchoose={(key) => (home = key)} {...field}>
            <option value="">{t.profiles.homeHere}</option>
            {#each computers as computer (computer.key)}
              <option value={computer.key}>{computer.name}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
    {#if chosen}
      <SwitchLine name={t.profiles.homeOrHere(chosen.name)} help={t.profiles.homeOrHereHelp} largerHelp get={() => orHere} set={(on) => (orHere = on)} />
    {/if}
    <!-- An address to type: of who chose to see that, and of the profile that already has one. -->
    {#if app.advanced || kept?.proxy}
      <div class={['flex flex-col gap-2', chosen && 'hidden']}>
        <Field label={t.profiles.proxy}>
          {#snippet children(field)}
            <input class="control h-12 text-13 max-mid:text-16" type="url" autocomplete="off" spellcheck="false" maxlength="500" {...field} bind:value={proxy} />
          {/snippet}
        </Field>
        <p class="text-13 text-muted">{t.profiles.proxyHelp}</p>
      </div>
    {/if}
    {#if proxy.trim() && !chosen}
      <Field label={t.profiles.user}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="500" {...field} bind:value={user} />
        {/snippet}
      </Field>
      <Field label={t.profiles.password}>
        {#snippet children(field)}
          <SecretInput {field} maxlength={500} placeholder={kept?.hasPassword ? t.profiles.passwordKept : undefined} bind:value={password} />
        {/snippet}
      </Field>
    {/if}
    {#if !first}
      <SwitchLine name={t.profiles.private} help={t.profiles.privateHelp} get={() => own} set={(on) => (own = on)} />
      <AgentToggles label={t.profiles.bots} bind:agentIds />
    {/if}
  </div>
</Dialog>

{#if removing}
  <Confirm icon="trash" title={t.profiles.removeAsk(title)} text={t.profiles.removeText} confirmLabel={t.profiles.remove} onconfirm={() => void remove()} oncancel={() => (removing = false)} />
{/if}
