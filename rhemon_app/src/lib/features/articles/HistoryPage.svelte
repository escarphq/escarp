<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ArticleHead from './ArticleHead.svelte';
	import ArticleTabs from './ArticleTabs.svelte';

	interface Props {
		slug: string;
		articleTitle: string;
		language: string;
		pageTitle: string;
		canonicalPath: string;
		heading: string;
		explanation: string;
		children: Snippet;
	}

	let {
		slug,
		articleTitle,
		language,
		pageTitle,
		canonicalPath,
		heading,
		explanation,
		children
	}: Props = $props();
</script>

<ArticleHead title={pageTitle} description="" {canonicalPath} indexable={false} />

<PageLayout title={pageTitle}>
	<div class="history-page">
		<ArticleTabs {slug} active="history" />
		<header>
			<h1 lang={language} dir={getContentDirection(language)}>{articleTitle}</h1>
			<p>{heading}</p>
		</header>
		<p class="explanation">{explanation}</p>
		{@render children()}
	</div>
</PageLayout>

<style>
	.history-page {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	header {
		display: grid;
		gap: var(--space-1);
		overflow-wrap: anywhere;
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
		font-size: var(--font-size-lg);
	}

	.explanation {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}
</style>
