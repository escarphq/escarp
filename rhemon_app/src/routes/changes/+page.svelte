<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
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

<PageLayout title={m.changes_title()}>
	<div class="changes-page">
		<header>
			<h1>{m.changes_title()}</h1>
			<p>{m.changes_lead()}</p>
		</header>
		<ChangesView
			{data}
			{basePath}
			emptyText={m.changes_empty()}
			paginationLabel={m.changes_pages()}
		/>
	</div>
</PageLayout>

<style>
	.changes-page {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h1 {
		font-size: var(--font-size-title);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}

	header p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}
</style>
