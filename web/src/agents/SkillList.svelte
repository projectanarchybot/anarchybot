<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { SKILL_ICONS } from '../skills/drafts'
  import { latestSkills } from '../skills/latest'
  import IconTile from '../ui/IconTile.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** The skills of the team, and which of them this agent knows. */
  type Props = { workspace: Workspace; chosen: string[] }
  let { workspace, chosen = $bindable() }: Props = $props()

  const app = useApp()
  const asked = latestSkills(app, () => workspace.skillsRev)
  const skills = $derived(asked.value?.skills ?? [])
</script>

{#if skills.length > 0}
  <section class="card gap-2.5!">
    <h3 class="text-15 font-semibold">{t.skills.title}</h3>
    <ul class="flex flex-col gap-1">
      {#each skills as skill (skill.id)}
        {#snippet lead()}<IconTile icon={SKILL_ICONS[skill.icon]} tone={skill.color} />{/snippet}
        <li>
          <SwitchLine
            {lead}
            name={skill.name}
            help={skill.about}
            checked={chosen.includes(skill.id)}
            onchange={(on) => (chosen = on ? [...chosen, skill.id] : chosen.filter((other) => other !== skill.id))}
          />
        </li>
      {/each}
    </ul>
  </section>
{/if}
