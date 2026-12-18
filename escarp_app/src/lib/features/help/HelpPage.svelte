<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { HELP_CATEGORIES, type HelpCategorySlug } from './categories.ts';
	import { resolveHelpCategoryPath } from './links.ts';
	import { HELP_MESSAGES } from './messages.ts';

	interface Props {
		title?: string;
		description?: string;
		category?: HelpCategorySlug;
		indexable?: boolean;
		children: Snippet;
	}

	let { title, description, category, indexable = true, children }: Props = $props();

	const helpPath = resolve('/help');
	const canonicalUrl = $derived(new URL(page.url.pathname, page.url.origin).href);
	const documentTitle = $derived(title ? `${title} · ${HELP_MESSAGES.name}` : HELP_MESSAGES.name);
</script>

<svelte:head>
	{#if description}
		<meta name="description" content={description} />
	{/if}
	{#if indexable}
		<link rel="canonical" href={canonicalUrl} />
	{:else}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

<PageLayout title={documentTitle}>
	<div class="help-page">
		<div class="bar">
			<nav aria-label={HELP_MESSAGES.breadcrumbs}>
				<ol>
					<li>
						<a href={helpPath} aria-current={page.url.pathname === helpPath ? 'page' : undefined}>
							{HELP_MESSAGES.name}
						</a>
					</li>
					{#if category}
						<li>
							<ChevronRight class="separator" aria-hidden="true" />
							<a href={resolveHelpCategoryPath(category)}>{HELP_CATEGORIES[category].title}</a>
						</li>
					{/if}
				</ol>
			</nav>
			<a class="back" href={resolve('/')}>
				<ArrowLeft class="back-icon" aria-hidden="true" />
				{HELP_MESSAGES.backToEncyclopedia}
			</a>
		</div>
		{@render children()}
	</div>
</PageLayout>

<style>
	.help-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-6);
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-1) var(--space-5);
		padding-block-end: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
	}

	ol {
		display: flex;
		flex-wrap: wrap;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
	}

	.bar a {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control-sm);
		color: var(--color-text-muted);
		text-decoration: none;
	}

	li:first-child a {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}

	.bar a:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.bar :global(.separator),
	.bar :global(.back-icon) {
		flex: none;
		inline-size: var(--font-size-md);
		block-size: var(--font-size-md);
	}

	.bar :global(.separator) {
		margin-inline: var(--space-2);
		color: var(--color-text-muted);
	}

	@media (width < 48rem) {
		.help-page {
			gap: var(--space-5);
		}
	}
</style>
