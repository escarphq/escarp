<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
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
			<div class="facts">
				{#if article.language}
					<span>{formatLanguageName(article.language)}</span>
				{/if}
				<TextKindLabel kind={article.textKind} />
			</div>
			{#if article.revision.summaryRedacted}
				<p class="summary">{m.revision_summary_removed()}</p>
			{:else if article.revision.summary}
				<p class="summary" lang={article.language} dir={direction}>{article.revision.summary}</p>
			{/if}
			<p class="meta">
				<InlineMessage
					message={(date: string, author: string) => describeLastChange(article, date, author)}
				>
					<time datetime={article.updatedAt} title={formatRevisionTimestamp(article.updatedAt)}>
						{formatRevisionDate(article.updatedAt)}
					</time>
					{#snippet second()}
						{#if article.revision.author}
							<ProfileLink
								username={article.revision.author.username}
								kind={article.revision.author.kind}
							/>
						{/if}
					{/snippet}
				</InlineMessage>
			</p>
		</li>
	{/each}
</ol>

<style>
	.article-list {
		margin: 0;
		padding: 0;
		list-style: none;
		container: article-list / inline-size;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0 var(--space-3);
		padding-block: var(--space-2);
		line-height: var(--line-height-normal);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.title {
		font-weight: var(--font-weight-semibold);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.title:hover {
		text-decoration: underline;
	}

	.facts,
	.meta {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.facts {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0 var(--space-3);
	}

	.summary,
	.meta {
		flex-basis: 100%;
		grid-column: 1 / -1;
	}

	.summary {
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	@container article-list (width >= 52rem) {
		li {
			display: grid;
			grid-template-columns: auto minmax(0, 1fr) 18rem;
		}

		.summary {
			grid-column: 1 / 3;
		}

		.meta {
			grid-area: 1 / 3 / span 2;
		}
	}

	.meta :global(a) {
		text-decoration: none;
	}

	.meta :global(a:hover) {
		text-decoration: underline;
	}
</style>
