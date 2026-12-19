<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ArticleHead from '#lib/features/articles/ArticleHead.svelte';
	import ArticleReader from '#lib/features/articles/ArticleReader.svelte';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import { describeArticle } from '#lib/features/articles/metadata.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const article = $derived(data.article);
	const articlePath = $derived(resolve('/articles/[slug]', { slug: article.slug }));

	function describeLastEdit(date: string, author: string): string {
		return article.revision.author
			? m.article_last_edited_by({ date, author })
			: m.article_last_edited({ date });
	}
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
				<InlineMessage message={describeLastEdit}>
					<time datetime={article.revision.createdAt}>
						{formatRevisionDate(article.revision.createdAt)}
					</time>
					{#snippet second()}
						{#if article.revision.author}
							<ProfileLink username={article.revision.author.username} />
						{/if}
					{/snippet}
				</InlineMessage>
				<a href={resolve('/articles/[slug]/history', { slug: article.slug })}>
					{m.article_view_history()}
				</a>
			</p>
		{/snippet}
	</ArticleReader>
</PageLayout>
