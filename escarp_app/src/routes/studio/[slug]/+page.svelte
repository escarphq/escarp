<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Studio from '#lib/features/studio/Studio.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	function resolveMedia() {
		return undefined;
	}
</script>

<svelte:head>
	<title>Studio · Escarp</title>
</svelte:head>

{#key data.article.revision.id}
	<Studio article={data.article} {resolveMedia} />
{/key}
