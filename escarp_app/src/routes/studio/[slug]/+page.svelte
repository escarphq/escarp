<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { AssetId } from '#lib/features/documents/types.ts';
	import Studio from '#lib/features/studio/Studio.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	function resolveMedia(assetId: AssetId) {
		return data.article.media[assetId];
	}
</script>

<svelte:head>
	<title>Studio · Escarp</title>
</svelte:head>

{#key data.slug}
	<Studio
		slug={data.slug}
		document={data.article.document}
		{resolveMedia}
		availableDocuments={data.availableDocuments}
	/>
{/key}
