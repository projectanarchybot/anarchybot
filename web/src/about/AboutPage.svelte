<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { everyFact, everyItem } from '../lib/everyItem'
  import { latest } from '../lib/latest.svelte'
  import { plain } from '../lib/mention'
  import { t } from '../lib/page-texts'
  import type { Fact, KnownQuestion, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { ABOUT_PARTS, APPS, type AboutPart } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import CorrectDialog from './CorrectDialog.svelte'
  import Diary from './Diary.svelte'
  import Documents from './Documents.svelte'
  import Facts from './Facts.svelte'
  import Forgotten from './Forgotten.svelte'
  import NoteChanges from './NoteChanges.svelte'
  import ImportDialog from './ImportDialog.svelte'
  import { originOf, UNDO_STAYS_MS } from './origin'
  import Questions from './Questions.svelte'
  import TidyDialog from './TidyDialog.svelte'
  import UnkeptCard from './UnkeptCard.svelte'

  type Props = { workspace: Workspace; part: AboutPart }
  let { workspace, part }: Props = $props()

  const app = useApp()
  /** Another one when what is known changed, or when it is that of another project. */
  const revision = $derived(`${workspace.project?.id} ${workspace.memoryRev}`)
  const known = latest(() => {
    void revision
    return () => everyFact(app, false)
  })
  const archive = latest(() => {
    void revision
    return () => everyFact(app, true)
  })
  const documents = latest(() => {
    void workspace.itemsRev
    return async () => {
      const [items, files] = await Promise.all([everyItem(app, { kind: 'document' }), app.ask({ type: 'documentFiles' })])
      return { items, files: new Map(files.map((file) => [file.itemId, file])) }
    }
  })

  let searching = $state(false)
  let query = $state('')
  const wanted = $derived(searching ? plain(query.trim()) : '')
  const holds = (...said: (string | undefined)[]): boolean => said.some((words) => words && plain(words).includes(wanted))
  const matching = (facts: Fact[]) =>
    wanted === '' ? facts : facts.filter((fact) => holds(fact.text, fact.former?.text, t.about.subjects[fact.subject], originOf(fact, app, Date.now())))
  const facts = $derived(known.value && matching(known.value))
  const forgotten = $derived(archive.value && matching(archive.value))
  const kept = $derived(
    documents.value && wanted === ''
      ? documents.value.items
      : documents.value?.items.filter((item) => holds(item.title)),
  )
  const nothingFound = $derived(wanted !== '' && facts?.length === 0 && forgotten?.length === 0 && kept?.length === 0)

  let importing = $state(false)
  let tidying = $state(false)
  let shelf = $state<Documents>()
  let correcting = $state.raw<Fact>()
  /** Characters the other pinned sentences already take of the room for them. */
  const taken = $derived(
    (known.value ?? []).filter((fact) => fact.pinned && fact.id !== correcting?.id).reduce((sum, fact) => sum + [...fact.text].length, 0),
  )

  let failure = $state<string>()
  const say = (error: unknown) => (failure = why(error))
  /** What was just forgotten, while it can be brought back from here. */
  let gone = $state<string>()
  let going: ReturnType<typeof setTimeout>

  function forget(id: string) {
    failure = undefined
    app.ask({ type: 'removeMemoryNote', id }).then(() => {
      gone = id
      clearTimeout(going)
      going = setTimeout(() => (gone = undefined), UNDO_STAYS_MS)
    }, say)
  }

  /** Something done to one sentence at once: the list follows what the server then holds. */
  function act(question: KnownQuestion) {
    failure = undefined
    app.ask(question).catch(say)
  }

  function bringBack(id: string) {
    if (gone === id) gone = undefined
    act({ type: 'restoreFact', id })
  }

  $effect(() => () => clearTimeout(going))
</script>

{#snippet actions()}
  <IconButton icon="search" label={t.about.search} size={44} iconSize={20} pressed={searching} onclick={() => (searching = !searching)} />
  {#if app.participates}<RowMenu label={t.about.options} size={44} iconSize={20} items={[{ name: t.about.tidy, chosen: () => (tidying = true) }]} />{/if}
  {#if !narrow.current}
    <Button class="flex h-11 items-center gap-2 px-4.5" onclick={() => (importing = true)}><Icon name={more.download} size={16} />{t.about.bring}</Button>
  {:else if part === 'documents'}
    <IconButton icon="plus" label={t.about.keepDocument} size={44} iconSize={22} look="strong" onclick={() => shelf?.choose()} />
  {/if}
{/snippet}

{#snippet side()}
  <NoteChanges {revision} />
  <Questions {revision} />
  <UnkeptCard />
  <Diary />
{/snippet}

{#snippet heading(name: string)}
  {#if wanted !== ''}<h2 class="pt-1 text-18 font-semibold">{name}</h2>{/if}
{/snippet}

<SectionPage app="sobre" back={narrow.current ? APPS : undefined} aside={actions} close>
  <div class="flex flex-col gap-3">
    <div class="flex flex-none mid:mb-2 mid:self-start">
      <Segmented
        label={t.about.parts}
        fill={narrow.current}
        options={[
          { value: 'known', label: t.about.known },
          { value: 'documents', label: t.about.documents },
          { value: 'forgotten', label: t.about.forgotten },
        ]}
        bind:value={() => part, (chosen) => location.replace(ABOUT_PARTS[chosen])}
      />
    </div>
    {#if searching}
      <!-- svelte-ignore a11y_autofocus (it was just asked for) -->
      <input class="control h-11 flex-none max-mid:text-16" type="search" aria-label={t.about.searchFor} placeholder={t.about.searchFor} autofocus bind:value={query} />
    {/if}
    {#if failure ?? known.failure ?? archive.failure ?? documents.failure}
      <Alert>{failure ?? known.failure ?? archive.failure ?? documents.failure}</Alert>
    {/if}
    {#if gone !== undefined}
      <p class="flex flex-none items-center gap-3 px-1" role="status">
        {t.about.forgot}
        <Button look="quiet" class="h-11 px-2" onclick={() => bringBack(gone!)}>{t.things.undo}</Button>
      </p>
    {/if}
    <!-- On a phone what waits for an answer comes before the list. -->
    {#if narrow.current && part === 'known' && wanted === ''}
      <NoteChanges {revision} />
      <Questions {revision} />
    {/if}
    {#if nothingFound}<p class="px-1 py-2 text-muted">{t.about.nothingFound}</p>{/if}
    {#if facts && (wanted === '' ? part === 'known' : facts.length > 0)}
      {@render heading(t.about.known)}
      <Facts {facts} searched={wanted !== ''} onask={act} oncorrect={(fact) => (correcting = fact)} onforget={forget} />
    {/if}
    <!-- Kept mounted on its part, so that the button of the header reaches it. -->
    {#if kept && (wanted === '' ? part === 'documents' : kept.length > 0)}
      {@render heading(t.about.documents)}
      <Documents bind:this={shelf} items={kept} files={documents.value!.files} searched={wanted !== ''} />
    {/if}
    {#if forgotten && (wanted === '' ? part === 'forgotten' : forgotten.length > 0)}
      {@render heading(t.about.forgotten)}
      <Forgotten facts={forgotten} searched={wanted !== ''} onbring={bringBack} />
    {/if}
    {#if narrow.current && part === 'known' && wanted === ''}
      <UnkeptCard />
      <Diary />
      <Button class="flex h-13 flex-none items-center justify-center gap-2" onclick={() => (importing = true)}>
        <Icon name={more.download} size={16} />{t.about.bring}
      </Button>
    {/if}
  </div>
</SectionPage>

{#if !narrow.current}
  <aside class="flex w-80 flex-none flex-col gap-3 overflow-y-auto wide:w-104" aria-label={t.about.beside}>
    {@render side()}
  </aside>
{/if}

{#if correcting}<CorrectDialog fact={correcting} {taken} onforget={forget} onclose={() => (correcting = undefined)} />{/if}
{#if importing}<ImportDialog {revision} onclose={() => (importing = false)} />{/if}
{#if tidying}<TidyDialog onclose={() => (tidying = false)} />{/if}
