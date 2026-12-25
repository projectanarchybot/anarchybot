<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { FreeBusyChoices } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { namesOf } from '../things/me'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import FreeBusyDay from './FreeBusyDay.svelte'

  const app = useApp()
  const asking = new Asking()
  const id = $props.id()

  let choices = $state.raw<FreeBusyChoices>()
  let seeing = $state.raw<{ id: string; name: string }>()

  const others = $derived(namesOf(app).people)

  app.ask({ type: 'freeBusyChoices' }).then(
    (told) => (choices = told),
    (error: unknown) => (asking.failure = why(error)),
  )

  function tell(person: string, on: boolean) {
    void asking.inTurn([person, on], async () => (choices = await app.ask({ type: 'setFreeBusy', person, on })))
  }
</script>

<!-- Off until the person turns it on, for one of the house at a time, and only the hours are told. -->
<section class="card flex-none gap-1! rounded-3xl! p-5!" aria-labelledby="{id}-title">
  <header class="flex items-center gap-3 pb-2">
    <IconTile icon="calendar" tone="red" />
    <div class="min-w-0">
      <h2 class="text-16 font-semibold" id="{id}-title">{t.freeBusy.title}</h2>
      <p class="text-13 text-muted">{t.freeBusy.help}</p>
    </div>
  </header>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#each others as person (person.id)}
    <div class="flex items-center gap-3">
      <div class="min-w-0 flex-1">
        <SwitchLine
          name={t.freeBusy.tell(person.name)}
          disabled={!choices}
          get={() => choices?.viewers.includes(person.id) ?? false}
          set={(on) => tell(person.id, on)}
        />
      </div>
      {#if choices?.open.includes(person.id)}
        <Button class="h-10 px-4" onclick={() => (seeing = person)}>{t.freeBusy.see}</Button>
      {/if}
    </div>
  {/each}
</section>

{#if seeing}
  <TitledModal title={t.freeBusy.ask(seeing.name)} onclose={() => (seeing = undefined)}>
    <FreeBusyDay person={seeing.id} />
  </TitledModal>
{/if}
