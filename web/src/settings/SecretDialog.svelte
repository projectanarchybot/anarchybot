<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, Secret } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'

  /** Without a secret, keeps a new one. */
  type Props = { secret?: Secret; agents: Agent[]; onclose: () => void }
  let { secret, agents, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let name = $state(untrack(() => secret?.name ?? ''))
  /** Lives only while the dialog is open. */
  let value = $state('')
  let agentIds = $state(untrack(() => [...(secret?.agentIds ?? [])]))

  async function save() {
    if (name.trim() === '' || (!secret && value === '')) return
    const question = {
      type: 'putSecret',
      id: secret?.id ?? newId(),
      name: name.trim(),
      value: value || undefined,
      agentIds,
    } as const
    if (await asking.run(() => app.change(question))) onclose()
  }

  async function remove(id: string) {
    if (await asking.run(() => app.change({ type: 'removeSecret', id }))) onclose()
  }
</script>

<Dialog title={secret ? t.vault.change : t.vault.add} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={save}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.form.name}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus {...field} bind:value={name} />
      {/snippet}
    </Field>
    <Field label={secret ? t.vault.newValue : t.vault.value}>
      {#snippet children(field)}
        <SecretInput {field} bind:value placeholder={secret ? t.keepEmpty : undefined} />
      {/snippet}
    </Field>
    <fieldset>
      <legend class="mb-1 font-medium">{t.vault.who}</legend>
      {#each choosable(agents) as agent (agent.id)}
        <label class="flex min-h-11 items-center gap-3">
          <AgentBadge {agent} size={28} />
          <span class="flex-1">{agent.name}</span>
          <input type="checkbox" class="size-5 accent-blue" value={agent.id} bind:group={agentIds} />
        </label>
      {/each}
    </fieldset>
    {#if secret}
      <RemoveButton
        class="h-10 self-start px-4.5 max-mid:h-11"
        label={t.vault.remove}
        title={t.vault.removeTitle(secret.name)}
        text={t.vault.removeText}
        onremove={() => void remove(secret.id)}
      />
    {/if}
  </div>
</Dialog>
