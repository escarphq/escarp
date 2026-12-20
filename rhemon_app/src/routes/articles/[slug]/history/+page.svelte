<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ArticleHead from '#lib/features/articles/ArticleHead.svelte';
	import ArticleTabs from '#lib/features/articles/ArticleTabs.svelte';
	import RevisionHistory from '#lib/features/articles/RevisionHistory.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const pageTitle = $derived(m.revision_history_title({ title: data.title }));
</script>

<ArticleHead
	title={pageTitle}
	description=""
	canonicalPath={resolve('/articles/[slug]/history', { slug: data.slug })}
	indexable={false}
/>

<PageLayout title={pageTitle}>
	<div class="history-page">
		<ArticleTabs slug={data.slug} active="history" />
		<header>
			<h1 lang={data.page.language} dir={getContentDirection(data.page.language)}>{data.title}</h1>
			<p>{m.revision_history()}</p>
		</header>
		<p class="explanation">
			{m.revision_history_explanation()}
		</p>
		<RevisionHistory
			slug={data.slug}
			currentRevisionId={data.currentRevisionId}
			page={data.page}
			isFirstPage={data.isFirstPage}
		/>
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
	}

	h1 {
		font-size: var(--font-size-title);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
		overflow-wrap: break-word;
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
