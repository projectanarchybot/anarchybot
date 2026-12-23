<script lang="ts">
  import { untrack } from 'svelte'
  import type { Agent, NamedRole, PeopleQuestion, Person } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Field from '../ui/Field.svelte'
  import Modal from '../ui/Modal.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** What a role with a name can be, from the least. */
  const LEVELS = ['viewer', 'member', 'admin'] as const

  type Props = {
    named: NamedRole | 'admin' | 'new'
    people: Person[]
    agents: Agent[]
    ask: (question: PeopleQuestion) => void
    onclose: () => void
  }
  let { named, people, agents, ask, onclose }: Props = $props()

  const id = $props.id()
  // Opened for one role, which stays as it was opened while it is written.
  const role = untrack(() => (typeof named === 'object' ? named : undefined))
  const builtIn = untrack(() => named === 'admin')

  let name = $state(role?.name ?? '')
  let level = $state((role?.role ?? 'member') as (typeof LEVELS)[number])
  let answers = $state(role?.answers ?? true)
  let every = $state(!role?.bots)
  let chosen = $state.raw(role?.bots ?? [])

  const holders = $derived(people.filter((one) => (builtIn ? one.role === 'admin' && !one.roleId : one.roleId === role?.id)))
  const title = $derived(builtIn ? t.people.roles.admin : (role?.name ?? t.namedRoles.newTitle))

  function choose(bot: string, on: boolean) {
    chosen = on ? [...chosen, bot] : chosen.filter((one) => one !== bot)
  }

  function save(event: SubmitEvent) {
    event.preventDefault()
    if (name.trim() === '') return
    ask({
      type: 'putRole',
      named: {
        id: role?.id ?? newId(),
        name: name.trim(),
        role: level,
        answers: level !== 'viewer' && answers,
        ...(level === 'member' && !every && { bots: chosen }),
      },
    })
    onclose()
  }

  function remove(id: string) {
    ask({ type: 'removeRole', id })
    onclose()
  }
</script>

{#snippet who()}
  <div class="flex flex-col gap-1">
    <h3 class="font-medium">{t.namedRoles.who}</h3>
    <p class="text-13 text-muted">{holders.map((one) => one.name).join(', ') || t.namedRoles.nobody}</p>
  </div>
{/snippet}

<Modal labelledby="{id}-title" width={420} {onclose}>
  <DialogHeader id="{id}-title" {title} {onclose} />
  {#if builtIn}
    <div class="flex flex-col gap-4 overflow-y-auto px-6 pb-6 max-mid:px-5">
      <p>{t.namedRoles.cares}</p>
      {@render who()}
    </div>
  {:else}
    <form class="flex min-h-0 flex-col" onsubmit={save}>
      <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-2 max-mid:px-5">
        <Field label={t.namedRoles.name}>
          {#snippet children(field)}
            <input class="control h-12 max-mid:text-16" autocomplete="off" required maxlength={40} {...field} bind:value={name} />
          {/snippet}
        </Field>
        <div class="flex flex-col gap-2">
          <h3 class="font-medium">{t.namedRoles.level}</h3>
          <Segmented label={t.namedRoles.level} fill options={LEVELS.map((value) => ({ value, label: t.people.roles[value] }))} bind:value={level} />
        </div>
        {#if level !== 'viewer'}
          <SwitchLine name={t.namedRoles.answers} get={() => answers} set={(on) => (answers = on)} />
        {/if}
        {#if level === 'member'}
          <div class="flex flex-col">
            <SwitchLine name={t.namedRoles.allBots} get={() => every} set={(on) => (every = on)} />
            {#if !every}
              <h3 class="pt-2 text-13 text-muted">{t.namedRoles.bots}</h3>
              {#each agents as agent (agent.id)}
                <SwitchLine name={agent.name} get={() => chosen.includes(agent.id)} set={(on) => choose(agent.id, on)}>
                  {#snippet lead()}<Bot {agent} size={32} />{/snippet}
                </SwitchLine>
              {/each}
            {/if}
          </div>
        {/if}
        {#if role}
          {@render who()}
          {#if holders.length > 0}<p class="text-13 text-muted">{t.namedRoles.held}</p>{/if}
        {/if}
      </div>
      <div class="flex flex-none items-center justify-between gap-2 px-6 py-5 max-mid:px-5">
        {#if role && holders.length === 0}
          {const removed = $derived(role.id)}
          <Button look="danger" class="h-11 px-4.5" onclick={() => remove(removed)}>{t.namedRoles.remove}</Button>
        {/if}
        <Button look="strong" type="submit" class="ml-auto h-11 px-5">{t.form.save}</Button>
      </div>
    </form>
  {/if}
</Modal>
