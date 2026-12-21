<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath, resolveHistoryPath, resolveRevisionPath } from './address.ts';
	import type { RevisionInfo, RevisionPage } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';
	import HistoryEntryLine from './HistoryEntryLine.svelte';
	import HistoryList from './HistoryList.svelte';
	import HistoryPagination from './HistoryPagination.svelte';

	interface Props {
		page: RevisionPage;
		isFirstPage: boolean;
	}

	let { page, isFirstPage }: Props = $props();

	const direction = $derived(getContentDirection(page.language));
</script>

<HistoryList entries={page.revisions} emptyText={m.revision_history_empty()}>
	{#snippet entry(revision: RevisionInfo)}
		<HistoryEntryLine author={revision.author}>
			<a
				href={revision.id === page.headRevisionId
					? resolveArticlePath(page)
					: resolveRevisionPath(page, revision.id)}
			>
				<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
			</a>
			{#if revision.id === page.headRevisionId}
				<span class="current">{m.revision_current()}</span>
			{/if}
		</HistoryEntryLine>
		{#if revision.summaryRedacted}
			<p class="summary missing">{m.revision_summary_removed()}</p>
		{:else if revision.summary}
			<p class="summary" lang={page.language} dir={direction}>{revision.summary}</p>
		{:else if !revision.restoredFrom}
			<p class="summary missing">{m.revision_no_summary()}</p>
		{/if}
		{#if revision.restoredFrom}
			<p class="summary">
				<a href={resolveRevisionPath(page, revision.restoredFrom.revisionId)}>
					{m.revision_restored_from({
						date: formatRevisionTimestamp(revision.restoredFrom.createdAt)
					})}
				</a>
			</p>
		{/if}
	{/snippet}
</HistoryList>

{#if !isFirstPage || page.nextCursor}
	<HistoryPagination label={m.revision_history_pages()}>
		{#if !isFirstPage}
			<a href={resolveHistoryPath(page)}>{m.revision_newest()}</a>
		{/if}
		{#if page.nextCursor}
			<a href={resolveHistoryPath(page, page.nextCursor)}>{m.revision_older()}</a>
		{/if}
	</HistoryPagination>
{/if}

<style>
	a:has(time) {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	a:has(time):hover {
		text-decoration: underline;
	}

	.current {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-accent);
		border-radius: var(--radius-sm);
		color: var(--color-accent);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-normal);
	}

	.summary {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.missing {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
