<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import BotDetails from '#lib/features/developer-settings/BotDetails.svelte';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();
</script>

{#key params.bot}
	<BotDetails botId={params.bot} />
{/key}
