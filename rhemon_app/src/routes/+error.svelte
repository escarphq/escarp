<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { resolveArea, usesSiteShell } from '#lib/components/shell/area.ts';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { m } from '#lib/paraglide/messages.js';

	const notFound = $derived(page.status === 404);
	const unavailable = $derived(page.status === 503);
	const framed = $derived(usesSiteShell(resolveArea(page.route.id, true, page.url.pathname)));
	const heading = $derived(
		notFound
			? m.error_page_not_found_title()
			: unavailable
				? m.error_page_unavailable_title()
				: m.error_page_generic_title()
	);
	const message = $derived(
		notFound
			? m.error_page_not_found_text()
			: unavailable
				? m.error_page_unavailable_text()
				: m.error_page_generic_text()
	);
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

{#snippet links()}
	{#if unavailable}
		<RetryButton />
	{/if}
	<a href={resolve('/')}>{m.common_go_home()}</a>
	<a href={resolve('/search')}>{m.common_search_site()}</a>
{/snippet}

{#if framed}
	<PageFrame title={heading}>
		<div class="problem">
			<PageHeading title={heading} lead={message} />
			<p class="links">{@render links()}</p>
		</div>
	</PageFrame>
{:else}
	<PageLayout width="reading" title={heading}>
		<h1>{heading}</h1>
		<p class="message">{message}</p>
		<p class="links general">{@render links()}</p>
	</PageLayout>
{/if}

<style>
	.problem {
		display: grid;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-5);
		font-size: var(--font-size-sm);
	}

	h1 {
		margin-block-end: var(--space-3);
		font-size: var(--font-size-2xl);
	}

	.message {
		color: var(--color-text-muted);
		line-height: var(--line-height-reading);
	}

	.links.general {
		gap: var(--space-4);
		margin-block-start: var(--space-4);
		color: var(--color-text-muted);
		font-size: inherit;
		line-height: var(--line-height-reading);
	}
</style>
