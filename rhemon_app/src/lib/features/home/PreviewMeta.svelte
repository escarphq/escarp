<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ArticleListEntry } from '#lib/features/articles/api.ts';
	import { formatRevisionDate, formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { describeTextKind } from '#lib/features/articles/text-kind.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { sharesLanguage } from './arrangement.ts';

	interface Props {
		article: ArticleListEntry;
	}

	let { article }: Props = $props();

	const describeDate = $derived(
		article.revision.parentId === null ? m.articles_published : m.articles_updated
	);
	const showsLanguage = $derived(!sharesLanguage(article.language, getLocale()));
	const textKind = $derived(article.textKind !== 'article' ? article.textKind : undefined);
</script>

<p class="preview-meta">
	<span>
		<InlineMessage message={(date: string) => describeDate({ date })}>
			<time datetime={article.updatedAt} title={formatRevisionTimestamp(article.updatedAt)}>
				{formatRevisionDate(article.updatedAt)}
			</time>
		</InlineMessage>
	</span>
	{#if showsLanguage}
		<span>{formatLanguageName(article.language)}</span>
	{/if}
	{#if textKind}
		<span data-text-kind={textKind}>
			<span class="visually-hidden">{m.text_kind_label()}</span>
			{describeTextKind(textKind)}
		</span>
	{/if}
</p>

<style>
	.preview-meta {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-meta);
		line-height: var(--line-height-snug);
	}
</style>
