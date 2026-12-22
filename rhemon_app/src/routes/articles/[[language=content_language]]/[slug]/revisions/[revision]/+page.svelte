<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import ArticleHead from '#lib/features/articles/ArticleHead.svelte';
	import ArticleLicence from '#lib/features/articles/ArticleLicence.svelte';
	import ArticleOrigin from '#lib/features/articles/ArticleOrigin.svelte';
	import ArticleReader from '#lib/features/articles/ArticleReader.svelte';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import RevisionNotice from '#lib/features/articles/RevisionNotice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const article = $derived(data.article);
	const pageTitle = $derived(
		m.revision_page_title({
			title: displayArticleTitle(article.title),
			date: formatRevisionDate(article.revision.createdAt)
		})
	);
</script>

<ArticleHead
	title={pageTitle}
	description=""
	canonicalPath={resolveArticlePath(article)}
	indexable={false}
/>

<PageFrame title={pageTitle} flush>
	<ArticleReader {article} media={data.media} formulas={data.formulas} active={null}>
		{#snippet notice()}
			<RevisionNotice
				address={article}
				revision={article.revision}
				headRevisionId={data.headRevisionId}
			/>
		{/snippet}
		{#snippet footer()}
			{#if article.revision.licence}
				<ArticleLicence licence={article.revision.licence} address={article} scope="revision" />
			{/if}
			{#if article.translationSource}
				<ArticleOrigin source={article.translationSource} />
			{/if}
		{/snippet}
	</ArticleReader>
</PageFrame>
