<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import HistoryPagination from '#lib/features/articles/HistoryPagination.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeRecordFailure } from '../audit/failures.ts';
	import { RecordPage } from '../audit/record-page.svelte.ts';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { loadStoredRedactions, type StoredRedactionPage } from './api.ts';
	import CaseCheck from './CaseCheck.svelte';
	import { createListAddress, readCaseReferenceFilter } from './list-address.ts';
	import RedactionCaseFilter from './RedactionCaseFilter.svelte';
	import StoredRedactionEntry from './StoredRedactionEntry.svelte';

	const access = getConsoleAccess();
	const records = new RecordPage<StoredRedactionPage>();

	const before = $derived(page.url.searchParams.get('before'));
	const filter = $derived(readCaseReferenceFilter(page.url.searchParams));
	const caseReference = $derived(filter?.valid ? filter.text : null);

	$effect(() => {
		load();
	});

	function load() {
		const [cursor, wanted] = [before, caseReference];
		if (filter !== null && wanted === null) return;
		void records.load(() => loadStoredRedactions(cursor, wanted));
	}

	function describeEmptyPage(): string {
		if (before !== null) return m.console_record_page_empty();
		return caseReference === null
			? m.console_redactions_empty()
			: m.console_redaction_filter_empty();
	}
</script>

<ConsolePanel title={m.console_redactions_title()} description={m.console_redactions_explanation()}>
	{#snippet actions()}
		{#if access.can('content.redact')}
			<a class="new" href={resolve('/console/redactions/new')}>{m.console_redaction_new()}</a>
		{/if}
	{/snippet}
	<RedactionCaseFilter {filter} />
	{#if caseReference !== null && access.can('content.redact')}
		{#key caseReference}
			<CaseCheck {caseReference} />
		{/key}
	{/if}
	{#if filter !== null && !filter.valid}
		<p class="status">{m.console_redaction_filter_invalid()}</p>
	{:else if records.failure}
		<LoadFailure
			title={m.console_redactions_failed()}
			message={describeRecordFailure(records.failure)}
			onretry={load}
		/>
	{:else if records.page === null}
		<p class="status" role="status">{m.console_redactions_loading()}</p>
	{:else}
		<div class="records" aria-busy={records.loading}>
			{#if records.page.redactions.length === 0}
				<p class="status">{describeEmptyPage()}</p>
			{:else}
				<ol>
					{#each records.page.redactions as redaction (redaction.id)}
						<li><StoredRedactionEntry {redaction} /></li>
					{/each}
				</ol>
			{/if}
			{#if before !== null || records.page.nextBefore !== null}
				<HistoryPagination label={m.console_redactions_pages()}>
					{#if before !== null}
						<a href={resolve(createListAddress(caseReference, null))}>
							{m.console_record_newest()}
						</a>
					{/if}
					{#if records.page.nextBefore !== null}
						<a href={resolve(createListAddress(caseReference, records.page.nextBefore))}>
							{m.console_record_older()}
						</a>
					{/if}
				</HistoryPagination>
			{/if}
		</div>
	{/if}
</ConsolePanel>

<style>
	.new {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		padding-inline: var(--space-4);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.new:hover {
		background-color: var(--color-surface-muted);
	}

	.status {
		color: var(--color-text-muted);
	}

	ol {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		padding-block: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}
</style>
