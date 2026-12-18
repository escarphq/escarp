<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { InspectorTab } from '../session/studio-session.svelte.ts';

	interface Props {
		tab: InspectorTab;
	}

	let { tab }: Props = $props();
</script>

<div data-tab={tab}></div>
