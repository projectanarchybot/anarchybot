<script lang="ts">
  import { untrack } from 'svelte'
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { SitePassword } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import Credentials from './Credentials.svelte'
  import { kept, shortSite } from './kept.svelte'
  import TextField from './TextField.svelte'

  type Props = {
    /** Without a password, keeps a new one. */
    one?: SitePassword
    /** A password already written somewhere else, to be kept. */
    written?: string
    onkept?: () => void
    onclose: () => void
  }
  let { one, written, onkept, onclose }: Props = $props()

  /** What stands for a key that is kept, which the server never sends back. */
  const KEPT = '•'.repeat(16)

  const app = useApp()
  const asking = new Asking()
  let site = $state(untrack(() => (one ? shortSite(one.site) : '')))
  let user = $state(untrack(() => one?.user ?? ''))
  /** Lives only while the dialog is open. */
  let password = $state(untrack(() => written ?? ''))
  let agentIds = $state.raw(untrack(() => one?.agentIds ?? []))
  /** Left as it came, the key stays; written over, it is changed; emptied, it is taken away. */
  const keptKey = untrack(() => (one?.hasKey ? KEPT : ''))
  let codeKey = $state(keptKey)
  let byMail = $state(untrack(() => one?.byMail ?? false))
  let askEach = $state(untrack(() => one?.askEach ?? false))
  /** Whether the person has a mailbox here, once known. */
  let mailbox = $state<boolean>()
  app.ask({ type: 'mailAccounts' }).then((accounts) => (mailbox = accounts.length > 0), () => {})

  async function save() {
    // A click can leave the cursor among the dots: what is typed there is the key, without them.
    const typed = codeKey.replaceAll('•', '')
    const key = codeKey === keptKey || (codeKey && !typed) ? undefined : typed
    const question = { type: 'putSitePassword', id: one?.id ?? newId(), site: site.trim(), user, password: password || undefined, agentIds, codeKey: key, byMail, askEach } as const
    if (!(await asking.run(() => kept.change(app, question)))) return
    onkept?.()
    onclose()
  }
</script>

<Dialog title={one ? t.sites.change : t.sites.add} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <TextField label={t.sites.site} bind:value={site} inputmode="url" required />
    <Credentials bind:user bind:password placeholder={one ? t.keepEmpty : undefined} required={!one} />
    <Field label={t.sites.codeKey}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={codeKey} placeholder={t.sites.codeKeyEmpty} onfocus={(event) => event.currentTarget.select()} />
        <p class="text-13 text-muted">{t.sites.codeKeyHelp}</p>
      {/snippet}
    </Field>
    <SwitchLine
      name={t.sites.byMail}
      help={mailbox === false ? t.sites.noMailbox : t.sites.byMailHelp}
      largerHelp
      disabled={!mailbox && !byMail}
      get={() => byMail}
      set={(on) => (byMail = on)}
    />
    <SwitchLine name={t.sites.askEach} help={t.sites.askEachHelp} largerHelp get={() => askEach} set={(on) => (askEach = on)} />
    <fieldset>
      <legend class="mb-0.5 font-medium">{t.sites.who}</legend>
      {#each choosable(app.workspace?.agents ?? []) as agent (agent.id)}
        <SwitchLine
          name={agent.name}
          get={() => agentIds.includes(agent.id)}
          set={(on) => (agentIds = on ? [...agentIds, agent.id] : agentIds.filter((id) => id !== agent.id))}
        >
          {#snippet lead()}<Bot {agent} size={36} />{/snippet}
        </SwitchLine>
      {/each}
    </fieldset>
  </div>
</Dialog>
