<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>Draft · Studio · Escarp</title>
</svelte:head>

{#key data.draftId}
	<StudioLoader target={{ kind: 'draft', draftId: data.draftId }} resolveMedia={() => undefined} />
{/key}
