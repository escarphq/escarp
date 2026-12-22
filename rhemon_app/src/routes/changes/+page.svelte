<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import ChangesView from '#lib/features/changes/ChangesView.svelte';
	import { hasFilter } from '#lib/features/changes/query.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const basePath = resolve('/changes');
	const isIndexable = $derived(data.query.cursor === null && !hasFilter(data.query));
</script>

<svelte:head>
	<meta name="description" content={m.changes_description()} />
	<link rel="canonical" href={new URL(basePath, page.url.origin).href} />
	{#if !isIndexable}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

<PageFrame title={m.changes_title()}>
	<div class="changes-page">
		<PageHeading title={m.changes_title()} lead={m.changes_lead()} />
		<ChangesView
			{data}
			{basePath}
			emptyText={m.changes_empty()}
			paginationLabel={m.changes_pages()}
		/>
	</div>
</PageFrame>

<style>
	.changes-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}
</style>
