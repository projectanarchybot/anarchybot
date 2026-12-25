<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { BotPeople, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { t } from '../lib/page-texts'
  import Initial from '../people/Initial.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Select from '../ui/Select.svelte'

  type Use = 'change' | 'use' | 'none'

  type Props = { workspace: Workspace; agentId: string; name: string }
  let { workspace, agentId, name }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const id = $props.id()

  let told = $state.raw<BotPeople>()

  // Made again for another bot, as the form around it is.
  $effect(() => {
    app.ask({ type: 'botPeople', agentId }).then(
      (latest) => (told = latest),
      (error: unknown) => (asking.failure = why(error)),
    )
  })

  /** Whoever a bot is of uses it anyway, and so does who says it of one that is nobody's. */
  const others = $derived(
    (workspace.people ?? []).map((person, tone) => ({ ...person, tone })).filter((person) => person.id !== (told?.owner ?? workspace.me?.id ?? 'owner')),
  )

  const useOf = (person: string): Use => {
    const chosen = told?.people.find((one) => one.id === person)
    return chosen ? (chosen.changes ? 'change' : 'use') : 'none'
  }

  /** The people are read when its turn comes, so that one change does not undo the one before it. */
  function save(audience: BotPeople['audience'], people: () => BotPeople['people'], what: unknown = audience) {
    void asking.inTurn(what, async () => (told = await app.ask({ type: 'setBotPeople', agentId, audience, people: people() })))
  }

  function give(person: string, use: Use) {
    const given = () => {
      const rest = (told?.people ?? []).filter((one) => one.id !== person)
      return use === 'none' ? rest : [...rest, { id: person, changes: use === 'change' }]
    }
    save('chosen', given, [person, use])
  }
</script>

{#if told?.sets}
  <section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="{id}-title">
    <header class="flex items-center gap-3">
      <IconTile icon="users" tone="violet" />
      <h3 class="text-16 font-semibold" id="{id}-title">{t.botUse.title(name)}</h3>
    </header>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <div class="flex flex-col gap-3" role="radiogroup" aria-labelledby="{id}-title">
      {#each ['mine', 'everybody', 'chosen'] as const as audience (audience)}
        <label class="flex min-h-12 cursor-pointer items-center gap-3 rounded-2xl bg-field px-3.5">
          <input
            type="radio"
            class="size-5.5 flex-none accent-blue"
            name="{id}-audience"
            checked={told.audience === audience}
            onchange={() => save(audience, () => told!.people)}
          />
          <span class="font-semibold">{t.botUse.audience[audience]}</span>
        </label>
      {/each}
    </div>
    {#if told.audience === 'chosen'}
      <ul class="flex flex-col gap-1">
        {#each others as person (person.id)}
          {const use = $derived(useOf(person.id))}
          <li class="relative flex min-h-13 items-center gap-3 rounded-2xl has-focus-visible:ring-2 has-focus-visible:ring-blue">
            <Initial name={person.name} tone={person.tone} person={person.id} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate leading-5 font-medium">{person.name}</span>
              <span class="text-13 text-muted">{t.botUse[use]}</span>
            </span>
            <Icon name="chevronDown" size={18} class="flex-none text-muted" />
            <!-- The whole row is the choice: the list lies over it, unseen. -->
            <Select class="absolute! inset-0 opacity-0 [&>select]:size-full" aria-label={t.botUse.of(person.name)} value={use} onchoose={(chosen) => give(person.id, chosen as Use)}>
              {#each ['change', 'use', 'none'] as const as option (option)}
                <option value={option}>{t.botUse[option]}</option>
              {/each}
            </Select>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}
