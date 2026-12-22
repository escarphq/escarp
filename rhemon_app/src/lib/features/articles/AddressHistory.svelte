<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveLanguageHistoryPath, type ArticleAddress } from './address.ts';
	import type {
		AddressChange,
		AddressChangePage,
		LanguageHistoryEntry,
		TextKindChange,
		VersionChange
	} from './api.ts';
	import AddressChangeText from './AddressChangeText.svelte';
	import { formatRevisionTimestamp } from './format.ts';
	import HistoryEntryLine from './HistoryEntryLine.svelte';
	import HistoryList from './HistoryList.svelte';
	import HistoryPagination from './HistoryPagination.svelte';
	import { describeTextKind } from './text-kind.ts';
	import ArticleVersionLink from './ArticleVersionLink.svelte';

	interface Props {
		address: ArticleAddress;
		page: AddressChangePage;
		isFirstPage: boolean;
	}

	let { address, page, isFirstPage }: Props = $props();
</script>

{#snippet addressEntry(change: AddressChange)}
	<div class="entry">
		<HistoryEntryLine author={change.changedBy}>
			<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
		</HistoryEntryLine>
		<div class="change">
			<AddressChangeText {change} />
		</div>
	</div>
{/snippet}

{#snippet versionEntry(change: VersionChange)}
	<div class="entry">
		<HistoryEntryLine author={change.changedBy}>
			<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
		</HistoryEntryLine>
		<div class="change">
			<p>
				{#if change.kind === 'unlinked'}
					<InlineMessage message={(article: string) => m.language_history_unlinked({ article })}>
						<ArticleVersionLink version={change.article} />
					</InlineMessage>
				{:else if change.linkedArticle}
					{@const linked = change.linkedArticle}
					<InlineMessage
						message={(article: string, other: string) =>
							change.kind === 'translated'
								? m.language_history_translated({ article, source: other })
								: m.language_history_linked({ article, other })}
					>
						<ArticleVersionLink version={change.article} />
						{#snippet second()}<ArticleVersionLink version={linked} />{/snippet}
					</InlineMessage>
				{/if}
			</p>
		</div>
	</div>
{/snippet}

{#snippet textKindEntry(change: TextKindChange)}
	<div class="entry">
		<HistoryEntryLine author={change.changedBy}>
			<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
		</HistoryEntryLine>
		<div class="change">
			<p>
				<InlineMessage
					message={(previous: string, kind: string) => m.text_kind_changed({ previous, kind })}
				>
					<strong>{describeTextKind(change.previousTextKind)}</strong>
					{#snippet second()}<strong>{describeTextKind(change.textKind)}</strong>{/snippet}
				</InlineMessage>
			</p>
		</div>
	</div>
{/snippet}

<HistoryList
	entries={page.changes}
	emptyText={isFirstPage ? m.language_history_empty() : m.language_history_page_empty()}
>
	{#snippet entry(change: LanguageHistoryEntry)}
		{#if change.kind === 'address'}
			{@render addressEntry(change)}
		{:else if change.kind === 'text_kind'}
			{@render textKindEntry(change)}
		{:else}
			{@render versionEntry(change)}
		{/if}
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
	.entry {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1) var(--space-5);
	}

	.change {
		min-inline-size: 0;
	}

	@media (width >= 48rem) {
		.entry {
			grid-template-columns: 21rem minmax(0, 1fr);
		}
	}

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
