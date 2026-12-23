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
  import SwitchLine from '../ui/SwitchLine.svelte'
  import Credentials from './Credentials.svelte'
  import { kept, shortSite } from './kept.svelte'
  import TextField from './TextField.svelte'

  /** Without a password, keeps a new one. */
  type Props = { one?: SitePassword; onclose: () => void }
  let { one, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let site = $state(untrack(() => (one ? shortSite(one.site) : '')))
  let user = $state(untrack(() => one?.user ?? ''))
  /** Lives only while the dialog is open. */
  let password = $state('')
  let agentIds = $state.raw(untrack(() => one?.agentIds ?? []))

  async function save() {
    const question = { type: 'putSitePassword', id: one?.id ?? newId(), site: site.trim(), user, password: password || undefined, agentIds } as const
    if (await asking.run(() => kept.change(app, question))) onclose()
  }
</script>

<Dialog title={one ? t.sites.change : t.sites.add} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <TextField label={t.sites.site} bind:value={site} inputmode="url" required />
    <Credentials bind:user bind:password placeholder={one ? t.keepEmpty : undefined} required={!one} />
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
