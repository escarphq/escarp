<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ArticleHead from '#lib/features/articles/ArticleHead.svelte';
	import ArticleReader from '#lib/features/articles/ArticleReader.svelte';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import { describeArticle } from '#lib/features/articles/metadata.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const article = $derived(data.article);
	const articlePath = $derived(resolve('/articles/[slug]', { slug: article.slug }));
</script>

<ArticleHead
	title={article.title}
	description={describeArticle(article.document)}
	canonicalPath={articlePath}
	indexable
/>

<PageLayout title={article.title}>
	<ArticleReader {article} media={data.media} active="article">
		{#snippet footer()}
			<p>
				Last edited on
				<time datetime={article.revision.createdAt}>
					{formatRevisionDate(article.revision.createdAt)}
				</time>{article.revision.author ? ` by ${article.revision.author.username}` : ''}.
				<a href={resolve('/articles/[slug]/history', { slug: article.slug })}>View history</a>
			</p>
		{/snippet}
	</ArticleReader>
</PageLayout>
