<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import HistoryPagination from '#lib/features/articles/HistoryPagination.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ChangeFilters from './ChangeFilters.svelte';
	import ChangeLog from './ChangeLog.svelte';
	import type { ChangesPageData } from './load.ts';
	import { appendSearch, hasFilter } from './query.ts';

	interface Props {
		data: ChangesPageData;
		basePath: string;
		emptyText: string;
		paginationLabel: string;
		showsActor?: boolean;
	}

	let { data, basePath, emptyText, paginationLabel, showsActor = true }: Props = $props();

	const { query } = $derived(data);
	const isFirstPage = $derived(query.cursor === null);
	const changes = $derived(data.changes?.changes ?? []);
	const nextCursor = $derived(data.changes?.nextCursor ?? null);

	const emptyMessage = $derived.by(() => {
		if (hasFilter(query)) return m.changes_empty_filtered();
		return isFirstPage ? emptyText : m.changes_no_more();
	});

	function reload() {
		void invalidateAll();
	}
</script>

<div class="changes">
	<ChangeFilters filter={query} action={basePath} showsBotFilter={showsActor} />

	{#if data.changes === null}
		<p class="state" role="alert">
			{m.changes_failed()}
			<RetryButton onretry={reload} />
		</p>
	{:else if changes.length === 0}
		<p class="state">{emptyMessage}</p>
	{:else}
		<ChangeLog {changes} {showsActor} />
	{/if}

	{#if data.changes !== null && (!isFirstPage || nextCursor !== null)}
		<HistoryPagination label={paginationLabel}>
			{#if !isFirstPage}
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
				<a href={appendSearch(basePath, { ...query, cursor: null })}>{m.changes_newest()}</a>
			{/if}
			{#if nextCursor !== null}
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
				<a href={appendSearch(basePath, { ...query, cursor: nextCursor })}>{m.changes_older()}</a>
			{/if}
		</HistoryPagination>
	{/if}
</div>

<style>
	.changes {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.state {
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
