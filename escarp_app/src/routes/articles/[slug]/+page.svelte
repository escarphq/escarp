<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PageProps } from './$types';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import ArticleFigure from '#lib/features/articles/ArticleFigure.svelte';
	import FixturePreviewNotice from '#lib/features/articles/FixturePreviewNotice.svelte';
	import SubjectLabel from '#lib/features/articles/SubjectLabel.svelte';
	import { hasFreeLayout } from '#lib/features/documents/layout.ts';
	import type { AssetId } from '#lib/features/documents/types.ts';
	import ArticleDocument from '#lib/features/reader/ArticleDocument.svelte';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';

	let { data }: PageProps = $props();

	let readerView = $state(false);

	const article = $derived(data.article);
	const hasDesignedLayout = $derived(
		article !== undefined && hasFreeLayout(article.document.nodes[article.document.root])
	);

	function resolveMedia(assetId: AssetId) {
		return article?.media[assetId];
	}
</script>

<svelte:head>
	<meta name="description" content={data.summary.description} />
</svelte:head>

{#if article}
	<PageLayout title={data.summary.title}>
		<div class="article-page">
			<FixturePreviewNotice>
				This article uses local sample content. Editing and revision history are not available yet.
			</FixturePreviewNotice>
			<div class="article-toolbar">
				<SubjectLabel subject={data.summary.subject} />
				{#if hasDesignedLayout}
					<ReaderViewToggle bind:pressed={readerView} />
				{/if}
			</div>
			<ArticleDocument document={article.document} {resolveMedia} {readerView} />
		</div>
	</PageLayout>
{:else}
	<PageLayout width="reading" title={data.summary.title}>
		<article class="preview">
			<header>
				<SubjectLabel subject={data.summary.subject} />
				<h1>{data.summary.title}</h1>
				<p class="description">{data.summary.description}</p>
			</header>
			{#if data.summary.image}
				<ArticleFigure image={data.summary.image} priority />
			{/if}
			<p class="summary">{data.summary.summary}</p>
			<Notice title="Article reading is not available yet">
				The article reader is still in development. This page only shows a summary from the local
				development fixtures.
			</Notice>
		</article>
	</PageLayout>
{/if}

<style>
	.article-page {
		display: grid;
		gap: var(--space-5);
	}

	.article-toolbar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.preview {
		display: grid;
		gap: var(--space-5);
	}

	header {
		display: grid;
		gap: var(--space-2);
	}

	h1 {
		font-size: var(--font-size-title);
		letter-spacing: var(--letter-spacing-tight);
	}

	.description {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
	}

	.summary {
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
	}
</style>
