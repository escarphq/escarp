<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import type { AlternateVersion } from './language-versions.ts';

	interface Props {
		title: string;
		description: string;
		canonicalPath: string;
		indexable: boolean;
		alternates?: readonly AlternateVersion[];
	}

	let { title, description, canonicalPath, indexable, alternates = [] }: Props = $props();

	const canonicalUrl = $derived(new URL(canonicalPath, page.url.origin).href);
	const alternateLinks = $derived(
		alternates.length > 1 && alternates.every(({ language }) => language)
			? alternates.map(({ language, path }) => ({
					language,
					href: new URL(path, page.url.origin).href
				}))
			: []
	);
</script>

<svelte:head>
	<link rel="canonical" href={canonicalUrl} />
	{#each alternateLinks as { language, href } (language)}
		<link rel="alternate" hreflang={language} {href} />
	{/each}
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
