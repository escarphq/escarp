<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import type { ArticleListEntry } from './api.ts';
	import { formatRevisionDate, formatRevisionTimestamp } from './format.ts';
	import TextKindLabel from './TextKindLabel.svelte';
	import { displayArticleTitle, isTitleMissing } from './title.ts';

	interface Props {
		articles: ArticleListEntry[];
	}

	let { articles }: Props = $props();

	function describeLastChange(
		{ revision }: ArticleListEntry,
		date: string,
		author: string
	): string {
		if (revision.parentId === null) {
			return revision.author
				? m.articles_published_by({ date, author })
				: m.articles_published({ date });
		}
		return revision.author ? m.articles_updated_by({ date, author }) : m.articles_updated({ date });
	}
</script>

<ol class="article-list">
	{#each articles as article (article.id)}
		{@const direction = getContentDirection(article.language)}
		<li>
			<a
				class="title"
				href={resolveArticlePath(article)}
				lang={isTitleMissing(article.title) ? undefined : article.language}
				dir={isTitleMissing(article.title) ? undefined : direction}
			>
				{displayArticleTitle(article.title)}
			</a>
			<TextKindLabel kind={article.textKind} />
			<p class="meta">
				<InlineMessage
					message={(date: string, author: string) => describeLastChange(article, date, author)}
				>
					<time datetime={article.updatedAt} title={formatRevisionTimestamp(article.updatedAt)}>
						{formatRevisionDate(article.updatedAt)}
					</time>
					{#snippet second()}
						{#if article.revision.author}
							<ProfileLink username={article.revision.author.username} />
						{/if}
					{/snippet}
				</InlineMessage>
			</p>
			{#if article.revision.summaryRedacted}
				<p class="summary">{m.revision_summary_removed()}</p>
			{:else if article.revision.summary}
				<p class="summary" lang={article.language} dir={direction}>{article.revision.summary}</p>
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
		justify-self: self-start;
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
