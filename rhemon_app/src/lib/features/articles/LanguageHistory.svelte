<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveLanguageHistoryPath, type ArticleAddress } from './address.ts';
	import type { LanguageChange, LanguageChangePage } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';
	import HistoryEntryLine from './HistoryEntryLine.svelte';
	import HistoryList from './HistoryList.svelte';
	import HistoryPagination from './HistoryPagination.svelte';

	interface Props {
		address: ArticleAddress;
		page: LanguageChangePage;
		isFirstPage: boolean;
	}

	let { address, page, isFirstPage }: Props = $props();
</script>

<HistoryList
	entries={page.changes}
	emptyText={isFirstPage ? m.language_history_empty() : m.language_history_page_empty()}
>
	{#snippet entry(change: LanguageChange)}
		<HistoryEntryLine author={change.changedBy}>
			<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
		</HistoryEntryLine>
		<p>
			{#if change.previousLanguage}
				<InlineMessage
					message={(previous: string, language: string) =>
						m.language_changed({ previous, language })}
				>
					<strong>{formatLanguageName(change.previousLanguage)}</strong>
					{#snippet second()}<strong>{formatLanguageName(change.language)}</strong>{/snippet}
				</InlineMessage>
			{:else}
				<InlineMessage message={(language: string) => m.language_set({ language })}>
					<strong>{formatLanguageName(change.language)}</strong>
				</InlineMessage>
			{/if}
		</p>
	{/snippet}
</HistoryList>

{#if !isFirstPage || page.nextCursor}
	<HistoryPagination label={m.language_history_pages()}>
		{#if !isFirstPage}
			<a href={resolveLanguageHistoryPath(address)}>{m.language_newest()}</a>
		{/if}
		{#if page.nextCursor}
			<a href={resolveLanguageHistoryPath(address, page.nextCursor)}>{m.language_older()}</a>
		{/if}
	</HistoryPagination>
{/if}

<style>
	time {
		font-weight: var(--font-weight-medium);
	}

	p {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	strong {
		font-weight: var(--font-weight-semibold);
	}
</style>
