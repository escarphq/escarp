<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const notFound = $derived(page.status === 404);
	const unavailable = $derived(page.status === 503);
	const heading = $derived(
		notFound
			? m.error_page_not_found_title()
			: unavailable
				? m.error_page_unavailable_title()
				: m.error_page_generic_title()
	);
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout width="reading" title={heading}>
	<h1>{heading}</h1>
	<p>
		{#if notFound}
			{m.error_page_not_found_text()}
		{:else if unavailable}
			{m.error_page_unavailable_text()}
		{:else}
			{m.error_page_generic_text()}
		{/if}
	</p>
	<p class="links">
		{#if unavailable}
			<RetryButton />
		{/if}
		<a href={resolve('/')}>{m.common_go_home()}</a>
		<a href={resolve('/search')}>{m.common_search_escarp()}</a>
	</p>
</PageLayout>

<style>
	h1 {
		margin-block-end: var(--space-3);
		font-size: var(--font-size-2xl);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4);
		margin-block-start: var(--space-4);
	}
</style>
