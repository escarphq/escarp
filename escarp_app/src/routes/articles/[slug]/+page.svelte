<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PageProps } from './$types';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import ArticleFigure from '#lib/features/articles/ArticleFigure.svelte';
	import FixturePreviewNotice from '#lib/features/articles/FixturePreviewNotice.svelte';
	import SubjectLabel from '#lib/features/articles/SubjectLabel.svelte';
	import ArticlePreview from '#lib/features/article-preview/ArticlePreview.svelte';

	let { data }: PageProps = $props();
</script>

<svelte:head>
	<meta name="description" content={data.summary.description} />
</svelte:head>

{#if data.previewDocument}
	<PageLayout title={data.summary.title}>
		<div class="article-page">
			<FixturePreviewNotice>
				Temporary article preview with local sample content and a provisional layout. Article
				rendering, editing and revision history are not available yet.
			</FixturePreviewNotice>
			<ArticlePreview summary={data.summary} document={data.previewDocument} />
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
