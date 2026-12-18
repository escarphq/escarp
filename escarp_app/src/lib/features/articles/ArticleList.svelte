<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { ArticleListEntry } from './api.ts';
	import { formatRevisionDate, formatRevisionTimestamp } from './format.ts';

	interface Props {
		articles: ArticleListEntry[];
	}

	let { articles }: Props = $props();
</script>

<ol class="article-list">
	{#each articles as article (article.id)}
		<li>
			<a class="title" href={resolve('/articles/[slug]', { slug: article.slug })}>
				{article.title}
			</a>
			<p class="meta">
				{article.revision.parentId === null ? 'Published' : 'Updated'}
				<time datetime={article.updatedAt} title={formatRevisionTimestamp(article.updatedAt)}>
					{formatRevisionDate(article.updatedAt)}
				</time>
				{#if article.revision.author}
					by {article.revision.author.username}
				{/if}
			</p>
			{#if article.revision.summary}
				<p class="summary">{article.revision.summary}</p>
			{/if}
		</li>
	{/each}
</ol>

<style>
	.article-list {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.title {
		justify-self: start;
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.title:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.meta {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.summary {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}
</style>
