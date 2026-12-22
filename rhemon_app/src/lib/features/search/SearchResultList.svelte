<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import TextKindLabel from '#lib/features/articles/TextKindLabel.svelte';
	import { formatRevisionDate, formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { displayArticleTitle, isTitleMissing } from '#lib/features/articles/title.ts';
	import type { ArticleSearchResult } from './api.ts';

	interface Props {
		results: ArticleSearchResult[];
	}

	let { results }: Props = $props();
</script>

<ol>
	{#each results as { id, slug, language, title, updatedAt, excerpt, textKind } (id)}
		{@const direction = getContentDirection(language)}
		<li>
			<h3
				lang={isTitleMissing(title) ? undefined : language}
				dir={isTitleMissing(title) ? undefined : direction}
			>
				<a href={resolveArticlePath({ language, slug })}>{displayArticleTitle(title)}</a>
			</h3>
			{#if excerpt.length > 0}
				<p class="excerpt" lang={language} dir={direction}>
					{#each excerpt as { text, match }, index (index)}
						{#if match}<mark>{text}</mark>{:else}{text}{/if}
					{/each}
				</p>
			{/if}
			<div class="meta">
				<p>{formatLanguageName(language)}</p>
				<TextKindLabel kind={textKind} />
				<p>
					<InlineMessage message={(date: string) => m.articles_updated({ date })}>
						<time datetime={updatedAt} title={formatRevisionTimestamp(updatedAt)}>
							{formatRevisionDate(updatedAt)}
						</time>
					</InlineMessage>
				</p>
			</div>
		</li>
	{/each}
</ol>

<style>
	ol {
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		overflow-wrap: anywhere;
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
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

	.excerpt {
		max-inline-size: var(--measure-reading);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	.meta {
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.meta > :global(* + *)::before {
		margin-inline-end: var(--space-2);
		content: '\00b7' / '';
	}

	.meta :global(.text-kind-label) {
		padding: 0;
		border: none;
		border-radius: 0;
		background: none;
		color: inherit;
		font-size: inherit;
		font-weight: inherit;
	}
</style>
