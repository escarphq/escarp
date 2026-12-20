<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<title>{data.translation ? 'New translation' : 'New article'} · Studio · Rhemon</title>
</svelte:head>

{#key data.id}
	<StudioLoader target={{ kind: 'new', id: data.id, translation: data.translation }} />
{/key}
