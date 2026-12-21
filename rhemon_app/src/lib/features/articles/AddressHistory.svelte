<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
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
	import ArticleAddressText from './ArticleAddressText.svelte';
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
	<HistoryEntryLine author={change.changedBy}>
		<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
	</HistoryEntryLine>
	{#if change.previousLanguage !== change.language}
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
	{/if}
	{#if change.previousAddressRemoved || change.addressRemoved}
		<p>
			<InlineMessage
				message={(previous: string, address: string) => m.address_changed({ previous, address })}
			>
				{#if change.previousAddressRemoved}
					<em>{m.address_removed()}</em>
				{:else if change.previousSlug}
					<ArticleAddressText
						address={{ language: change.previousLanguage, slug: change.previousSlug }}
					/>
				{/if}
				{#snippet second()}
					{#if change.addressRemoved}
						<em>{m.address_removed()}</em>
					{:else if change.slug}
						<ArticleAddressText address={{ language: change.language, slug: change.slug }} />
					{/if}
				{/snippet}
			</InlineMessage>
		</p>
	{:else if change.previousSlug && change.slug}
		{@const previous = { language: change.previousLanguage, slug: change.previousSlug }}
		{@const current = { language: change.language, slug: change.slug }}
		<p>
			<InlineMessage
				message={(previous: string, address: string) => m.address_changed({ previous, address })}
			>
				<ArticleAddressText address={previous} />
				{#snippet second()}<ArticleAddressText address={current} />{/snippet}
			</InlineMessage>
		</p>
	{/if}
	{#if change.reasonRedacted}
		<p class="reason"><em>{m.address_change_reason_removed()}</em></p>
	{:else if change.reason}
		<p class="reason">
			<InlineMessage message={(reason: string) => m.address_change_reason({ reason })}>
				<bdi lang="">{change.reason}</bdi>
			</InlineMessage>
		</p>
	{/if}
{/snippet}

{#snippet versionEntry(change: VersionChange)}
	<HistoryEntryLine author={change.changedBy}>
		<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
	</HistoryEntryLine>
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
{/snippet}

{#snippet textKindEntry(change: TextKindChange)}
	<HistoryEntryLine author={change.changedBy}>
		<time datetime={change.createdAt}>{formatRevisionTimestamp(change.createdAt)}</time>
	</HistoryEntryLine>
	<p>
		<InlineMessage
			message={(previous: string, kind: string) => m.text_kind_changed({ previous, kind })}
		>
			<strong>{describeTextKind(change.previousTextKind)}</strong>
			{#snippet second()}<strong>{describeTextKind(change.textKind)}</strong>{/snippet}
		</InlineMessage>
	</p>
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

	.reason {
		color: var(--color-text-muted);
	}
</style>
