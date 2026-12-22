<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import { localizePathname } from '#lib/i18n/path-locale.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { baseLocale, locales, type Locale } from '#lib/paraglide/runtime.js';
	import { HELP_CATEGORIES, type HelpCategorySlug } from './categories.ts';
	import { resolveHelpCategoryPath, resolveHelpHomePath } from './links.ts';

	interface Props {
		title?: string;
		description?: string;
		category?: HelpCategorySlug;
		indexable?: boolean;
		children: Snippet;
	}

	let { title, description, category, indexable = true, children }: Props = $props();

	const helpPath = $derived(resolveHelpHomePath());
	const canonicalUrl = $derived(new URL(page.url.pathname, page.url.origin).href);
	const documentTitle = $derived(title ? m.help_page_title({ title }) : m.footer_help());

	function localizeUrl(locale: Locale): string {
		return new URL(localizePathname(page.url.pathname, locale), page.url.origin).href;
	}
</script>

<svelte:head>
	{#if description}
		<meta name="description" content={description} />
	{/if}
	{#if indexable}
		<link rel="canonical" href={canonicalUrl} />
		{#each locales as locale (locale)}
			<link rel="alternate" hreflang={locale} href={localizeUrl(locale)} />
		{/each}
		<link rel="alternate" hreflang="x-default" href={localizeUrl(baseLocale)} />
	{:else}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

{#snippet trail()}
	<div class="help-bar">
		<nav aria-label={m.help_breadcrumbs()}>
			<ol>
				<li>
					<a
						class="help-home"
						href={helpPath}
						aria-current={page.url.pathname === helpPath ? 'page' : undefined}
					>
						{m.footer_help()}
					</a>
				</li>
				{#if category}
					<li>
						<ChevronRight class="separator" aria-hidden="true" />
						<a href={resolveHelpCategoryPath(category)}>{HELP_CATEGORIES[category].title()}</a>
					</li>
				{/if}
			</ol>
		</nav>
		<a class="back" href={resolve('/')}>{m.help_back()}</a>
	</div>
{/snippet}

<PageFrame title={documentTitle} tabs={trail}>
	<div class="help-page">
		{@render children()}
	</div>
</PageFrame>

<style>
	.help-bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		column-gap: var(--space-5);
		font-size: var(--font-size-sm);
	}

	ol {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		align-items: center;
		min-inline-size: 0;
	}

	a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-lg);
		border-block-start: var(--size-place-marker) solid transparent;
		color: var(--color-text-muted);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.help-home {
		border-block-start-color: var(--color-place);
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}

	.help-bar :global(.separator) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-inline: var(--space-2);
		color: var(--color-text-muted);
	}

	.help-page {
		container: help-page / inline-size;
	}

	@media (width < 48rem) {
		.back {
			min-block-size: var(--size-control-sm);
			border-block-start: 0;
		}
	}

	@media (forced-colors: active) {
		.help-home {
			border-block-start-color: Highlight;
		}
	}
</style>
