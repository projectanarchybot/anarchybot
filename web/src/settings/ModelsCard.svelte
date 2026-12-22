<script lang="ts">
  import EngineList from '../engines/EngineList.svelte'
  import type { EngineInfo } from '../lib/protocol'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { engines: EngineInfo[]; wanted: boolean }
  let { engines, wanted }: Props = $props()
</script>

<SettingsCard group="modelos" {wanted}>
  <EngineList {engines} />
</SettingsCard>
