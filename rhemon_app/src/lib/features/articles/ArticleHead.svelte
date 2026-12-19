<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';

	interface Props {
		title: string;
		description: string;
		canonicalPath: string;
		indexable: boolean;
	}

	let { title, description, canonicalPath, indexable }: Props = $props();

	const canonicalUrl = $derived(new URL(canonicalPath, page.url.origin).href);
</script>

<svelte:head>
	<link rel="canonical" href={canonicalUrl} />
	{#if description}
		<meta name="description" content={description} />
		<meta property="og:description" content={description} />
	{/if}
	{#if !indexable}
		<meta name="robots" content="noindex" />
	{/if}
	<meta property="og:type" content="article" />
	<meta property="og:site_name" content="Rhemon" />
	<meta property="og:title" content={title} />
	<meta property="og:url" content={canonicalUrl} />
</svelte:head>
