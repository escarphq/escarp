<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PageProps } from './$types';
	import { findArticleTitle } from '#lib/features/documents/headings.ts';
	import { buildDocumentTree } from '#lib/features/documents/tree.ts';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import CanvasStudio from '#lib/features/studio/canvas/CanvasStudio.svelte';

	let { data }: PageProps = $props();

	const UNTITLED = 'Untitled article';

	const title = $derived(
		findArticleTitle(data.article.document, buildDocumentTree(data.article.document)) || UNTITLED
	);

	function resolveMedia(assetId: AssetId) {
		return data.article.media[assetId];
	}
</script>

<svelte:head>
	<title>{title} · Studio · Escarp</title>
</svelte:head>

<CanvasStudio slug={data.slug} {title} document={data.article.document} {resolveMedia} />
