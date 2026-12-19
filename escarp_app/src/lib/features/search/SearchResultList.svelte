<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { formatRevisionDate, formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { ARTICLE_LANGUAGE } from '#lib/features/articles/language.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleSearchResult } from './api.ts';

	interface Props {
		results: ArticleSearchResult[];
	}

	let { results }: Props = $props();
</script>

<ol>
	{#each results as { id, slug, title, updatedAt, excerpt } (id)}
		<li>
			<h3>
				<a href={resolve('/articles/[slug]', { slug })} lang={ARTICLE_LANGUAGE}>{title}</a>
			</h3>
			{#if excerpt.length > 0}
				<p class="excerpt" lang={ARTICLE_LANGUAGE}>
					{#each excerpt as { text, match }, index (index)}
						{#if match}<mark>{text}</mark>{:else}{text}{/if}
					{/each}
				</p>
			{/if}
			<p class="updated">
				<InlineMessage message={(date: string) => m.articles_updated({ date })}>
					<time datetime={updatedAt} title={formatRevisionTimestamp(updatedAt)}>
						{formatRevisionDate(updatedAt)}
					</time>
				</InlineMessage>
			</p>
		</li>
	{/each}
</ol>

<style>
	ol {
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		overflow-wrap: anywhere;
	}

	h3 {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-snug);
	}

	a {
		text-decoration: none;
	}

	a:hover {
		text-decoration: underline;
	}

	mark {
		background-color: transparent;
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}

	.excerpt,
	.updated {
		color: var(--color-text-muted);
	}

	.updated {
		font-size: var(--font-size-sm);
	}
</style>
