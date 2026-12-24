<script lang="ts">
  import KindSwitch from '../KindSwitch.svelte'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { NEW_SKILL_ID, skillHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { MOST_SKILLS } from './drafts'
  import Findings from './Findings.svelte'
  import ImportDialog from './ImportDialog.svelte'
  import { latestSkills } from './latest'
  import SkillCards from './SkillCards.svelte'
  import SkillEditor from './SkillEditor.svelte'
  import SkillPanel from './SkillPanel.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  const asked = latestSkills(app, () => workspace.skillsRev)
  const overview = $derived(asked.value)

  const route = $derived(app.route.page === 'skills' ? app.route : undefined)
  const id = $derived(route?.id)
  const editing = $derived(id === NEW_SKILL_ID || route?.mode !== undefined)
  const full = $derived((overview?.skills.length ?? 0) >= MOST_SKILLS)
  const empty = $derived(overview !== undefined && overview.skills.length === 0 && overview.proposals.length === 0)
  let importing = $state(false)
</script>

{#snippet add()}
  <div class="flex flex-none items-center gap-2">
    {#if !narrow.current}<KindSwitch {workspace} />{/if}
    {#if app.participates}
      <IconButton icon={more.folderSearch} label={t.skills.importTitle} look="outline" size={narrow.current ? 44 : 40} disabled={full} onclick={() => (importing = true)} />
      {#if narrow.current}
        <IconButton icon="plus" label={t.skills.add} look="strong" size={44} disabled={full} onclick={() => (location.hash = skillHref(NEW_SKILL_ID))} />
      {:else}
        <Button look="strong" class="h-10 px-4.5" disabled={full} onclick={() => (location.hash = skillHref(NEW_SKILL_ID))}>
          <span class="flex items-center gap-2"><Icon name="plus" size={16} />{t.skills.add}</span>
        </Button>
      {/if}
    {/if}
  </div>
{/snippet}

{#if editing && overview}
  {#key `${id} ${route?.mode}`}
    <SkillEditor {overview} id={id ?? NEW_SKILL_ID} change={route?.mode === 'change'} />
  {/key}
{:else}
  <!-- Without room for both, what is chosen takes the place of the list. -->
  {#if wide.current || id === undefined}
    <SectionPage title={t.skills.title} note={t.skills.note} aside={add}>
      <div class="flex flex-col gap-4">
        {#if narrow.current}<KindSwitch {workspace} fill />{/if}
        {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
        {#if full}<p class="text-muted">{t.skills.full(MOST_SKILLS)}</p>{/if}
        {#if empty}
          <div class="flex flex-col gap-1">
            <p class="font-semibold">{t.skills.none}</p>
            <p class="text-muted">{t.skills.noneHelp}</p>
          </div>
        {/if}
        {#if overview}
          {#if app.participates}<Findings {overview} revision={workspace.skillsRev} />{/if}
          <SkillCards {overview} selected={id} />
        {/if}
      </div>
    </SectionPage>
  {/if}
  {#if id !== undefined && overview}
    {#key id}<SkillPanel {workspace} {overview} {id} />{/key}
  {/if}
{/if}

{#if importing}
  <ImportDialog onclose={() => (importing = false)} />
{/if}
