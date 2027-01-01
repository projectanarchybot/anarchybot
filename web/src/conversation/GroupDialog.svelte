<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { PhotoChoice } from '../settings/photoChoice.svelte'
  import PhotoForm from '../settings/PhotoForm.svelte'
  import PhotoRow from '../settings/PhotoRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Face from '../ui/Face.svelte'
  import Field from '../ui/Field.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Select from '../ui/Select.svelte'
  import GroupFacts from './GroupFacts.svelte'
  import StopHere from './StopHere.svelte'

  /** How one group does things: its picture, what its bots are told and who writes there. */
  type Props = { conversation: ConversationView; onclose: () => void }
  let { conversation, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const photo = new PhotoChoice()
  // Opened as it was, which stays while it is written.
  const page = untrack(() => conversation.group!)
  const keptSrc = untrack(() => app.groupPhotoAddress(conversation.id, page.photo))
  const people = untrack(() => app.workspace?.people ?? [])
  const bots = $derived(app.agentsOf(conversation.agentIds))
  let refused = $state<string>()

  let told = $state(page.told)
  let who = $state(page.writers ? 'chosen' : 'everyone')
  let chosen = $state.raw(page.writers ?? untrack(() => [app.person]))
  let nobody = $state(false)

  /** Nothing is sent of what was not touched. */
  const writers = () => (who === 'everyone' ? undefined : chosen)
  const changedWriters = () => JSON.stringify(writers()?.toSorted()) !== JSON.stringify(page.writers?.toSorted())

  async function save() {
    nobody = app.manages && who === 'chosen' && chosen.length === 0
    if (nobody) return
    const conversationId = conversation.id
    const done = await asking.run(async () => {
      if (told.trim() !== page.told) await app.ask({ type: 'tellGroup', conversationId, told })
      if (app.manages && changedWriters()) await app.ask({ type: 'setWriters', conversationId, writers: writers() })
      if (photo.picked !== undefined) await app.ask({ type: 'setGroupPhoto', conversationId, photo: await photo.made() })
    })
    if (done) onclose()
  }
</script>

<PhotoForm choice={photo} title={t.inGroup.title} busy={asking.busy} {onclose} onsave={() => void save()}>
  <PhotoRow choice={photo} kept={keptSrc}>
    {#snippet preview(shown)}
      {#if shown}<Face name={conversation.title} src={shown} size={104} />{:else}<IconTile icon="users" tone="violet" size={104} />{/if}
    {/snippet}
  </PhotoRow>
  <Field label={t.inGroup.told}>
    {#snippet children(field)}
      <textarea class="control min-h-28 flex-none py-3 max-mid:text-16" rows={4} maxlength={2000} placeholder={t.inGroup.toldHint} {...field} bind:value={told}></textarea>
    {/snippet}
  </Field>
  {#if app.manages}
    <Field label={t.inGroup.writers} error={nobody ? t.inGroup.nobody : undefined}>
      {#snippet children(field)}
        <Select value={who} onchoose={(value) => (who = value)} {...field}>
          <option value="everyone">{t.inGroup.everyone}</option>
          <option value="chosen">{t.inGroup.chosen}</option>
        </Select>
      {/snippet}
    </Field>
    {#if who === 'chosen'}
      <div class="flex flex-none flex-col">
        {#each people as person (person.id)}
          <CheckRow
            name={app.otherPerson(person.id) ?? t.you}
            bind:checked={() => chosen.includes(person.id), (on) => (chosen = on ? [...chosen, person.id] : chosen.filter((id) => id !== person.id))}
          />
        {/each}
      </div>
    {/if}
  {/if}
  <!-- Here too, for the screens with nothing beside the talk. Done at once, not with the form. -->
  <div class="flex flex-none flex-col">
    <span class="font-medium">{t.inGroup.bots}</span>
    <ul>
      {#each bots as agent (agent.id)}
        <li class="flex min-h-13 items-center gap-3">
          <Bot {agent} size={32} still />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-medium">{agent.name}</span>
            {#if conversation.group?.stopped.includes(agent.id)}<span class="text-13 text-muted">{t.inGroup.stopped}</span>{/if}
          </span>
          <StopHere {conversation} {agent} onfail={(said) => (refused = said)} />
        </li>
      {/each}
    </ul>
  </div>
  <GroupFacts conversationId={conversation.id} />
  {#if refused}<Alert>{refused}</Alert>{/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</PhotoForm>
