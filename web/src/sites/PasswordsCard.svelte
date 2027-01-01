<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { list, since } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AgentColor, Brought, SitePassword } from '../lib/protocol'
  import type { Forgetting } from './forgetting'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import CertificateDialog from './CertificateDialog.svelte'
  import CertificateRows from './CertificateRows.svelte'
  import { passwordsIn } from './csv'
  import ImportDialog from './ImportDialog.svelte'
  import { kept, shortSite } from './kept.svelte'
  import KeptMenu from './KeptMenu.svelte'
  import KeptRow from './KeptRow.svelte'
  import PasswordDialog from './PasswordDialog.svelte'
  import SafeNote from './SafeNote.svelte'

  let { wanted }: { wanted: boolean } = $props()

  /** A site has no kind, so the rows only take turns. */
  const TONES: AgentColor[] = ['yellow', 'blue', 'violet']

  const app = useApp()
  const asking = new Asking()
  void asking.run(() => kept.change(app, { type: 'keptForPages' }))
  const sites = $derived(kept.now?.sites ?? [])
  const certificates = $derived(kept.now?.certificates ?? [])
  let sending = $state(false)

  /** `new` keeps one more; a password changes it. */
  let editing = $state.raw<SitePassword | 'new'>()
  /** A password or a certificate about to be forgotten. */
  let forgetting = $state.raw<Forgetting>()
  /** What was read from the file, to be chosen. */
  let found = $state.raw<Brought[]>()
  let unreadable = $state(false)
  let picker = $state<HTMLInputElement>()

  function detail({ user, agentIds, hasKey }: SitePassword): string {
    const names = list(app.agentsOf(agentIds).map((agent) => agent.name))
    const use = agentIds.length === 0 ? t.sites.unused : t.sites.usedBy(names)
    const what = [user, hasKey ? t.sites.keptCode : ''].filter(Boolean)
    return what.length > 0 ? `${list(what)}, ${use}` : use
  }

  function lastUse({ used }: SitePassword): string | undefined {
    if (!used) return undefined
    return [t.sites.lastUsed(since(used.at, roughNow())), used.bot, used.conversation].filter(Boolean).join(' · ')
  }

  /** The file is read here: only what the person chooses is sent. */
  async function read(input: HTMLInputElement) {
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    found = passwordsIn(await file.text())
    unreadable = !found
  }
</script>

<SettingsCard group="senhas" {wanted}>
  {#snippet action()}
    <IconButton icon="plus" label={t.sites.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (editing = 'new')} />
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if unreadable}<Alert>{t.sites.unreadable}</Alert>{/if}
  {#if sites.length > 0}
    <ul class="flex flex-col gap-2">
      {#each sites as one, place (one.id)}
        <li>
          <KeptRow icon="globe" tone={TONES[place % TONES.length]!} title={shortSite(one.site)} detail={detail(one)} last={lastUse(one)}>
            {#snippet end()}
              <KeptMenu
                name={shortSite(one.site)}
                onedit={() => (editing = one)}
                onforget={() => (forgetting = { title: t.sites.forgetTitle(shortSite(one.site)), text: t.sites.forgetText, question: { type: 'removeSitePassword', id: one.id } })}
              />
            {/snippet}
          </KeptRow>
        </li>
      {/each}
    </ul>
  {/if}
  {#if certificates.length > 0}
    <CertificateRows {certificates} onforget={(one) => (forgetting = one)} />
  {/if}
  <div class="flex flex-wrap gap-2">
    <Button class="h-11 px-4.5" onclick={() => (sending = true)}>{t.sites.certificate.add}</Button>
    <Button class="h-11 px-4.5" onclick={() => picker?.click()}>{t.sites.bring}</Button>
    <input class="hidden" type="file" accept=".csv,text/csv" aria-label={t.sites.bring} bind:this={picker} onchange={(event) => void read(event.currentTarget)} />
  </div>
  <SafeNote text={t.sites.safe} />
</SettingsCard>

{#if editing}
  <PasswordDialog one={editing === 'new' ? undefined : editing} onclose={() => (editing = undefined)} />
{/if}
{#if sending}
  <CertificateDialog onclose={() => (sending = false)} />
{/if}
{#if found}
  <ImportDialog {found} onclose={() => (found = undefined)} />
{/if}
{#if forgetting}
  <Confirm
    icon="trash"
    title={forgetting.title}
    text={forgetting.text}
    confirmLabel={t.sites.forget}
    onconfirm={() => {
      const { question } = forgetting!
      forgetting = undefined
      void asking.run(() => kept.change(app, question))
    }}
    oncancel={() => (forgetting = undefined)}
  />
{/if}
