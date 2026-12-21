<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import HistoryPagination from '#lib/features/articles/HistoryPagination.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { loadAuditPage, type AuditPage } from './api.ts';
	import AuditFilterForm from './AuditFilterForm.svelte';
	import AuditTable from './AuditTable.svelte';
	import { describeRecordFailure } from './failures.ts';
	import {
		createAuditQuery,
		hasAuditFilter,
		matchesAuditFilter,
		readAuditFilter
	} from './filter.ts';
	import { RecordPage } from './record-page.svelte.ts';

	const records = new RecordPage<AuditPage>();

	const search = $derived(page.url.search);
	const parameters = $derived(new URLSearchParams(search));
	const filter = $derived(readAuditFilter(parameters));
	const before = $derived(parameters.get('before'));
	const loaded = $derived(records.page?.entries ?? []);
	const entries = $derived(loaded.filter((entry) => matchesAuditFilter(entry, filter)));
	const filterIgnored = $derived(entries.length < loaded.length);

	$effect(() => {
		load();
	});

	function load() {
		const [wanted, cursor] = [filter, before];
		void records.load(() => loadAuditPage(wanted, cursor));
	}

	function resolvePage(cursor: string | null) {
		const query = createAuditQuery(filter, cursor);
		return resolve(query === '' ? '/console/audit-log' : `/console/audit-log?${query}`);
	}

	function describeEmptyPage(): string {
		if (filterIgnored) return m.console_audit_no_match_on_page();
		if (before !== null) return m.console_record_page_empty();
		return hasAuditFilter(filter) ? m.console_audit_no_match() : m.console_audit_empty();
	}
</script>

<ConsolePanel title={m.console_audit_title()} description={m.console_audit_explanation()}>
	<AuditFilterForm {filter} />
	{#if records.failure}
		<LoadFailure
			title={m.console_audit_failed()}
			message={describeRecordFailure(records.failure)}
			onretry={load}
		/>
	{:else if records.page === null}
		<p class="status" role="status">{m.console_audit_loading()}</p>
	{:else}
		<div class="records" aria-busy={records.loading}>
			{#if filterIgnored}
				<Notice title={m.console_audit_filter_ignored_title()}>
					{m.console_audit_filter_ignored_text()}
				</Notice>
			{/if}
			{#if entries.length > 0}
				<AuditTable {entries} />
			{:else}
				<p class="status">{describeEmptyPage()}</p>
			{/if}
			{#if before !== null || records.page.nextBefore !== null}
				<HistoryPagination label={m.console_audit_pages()}>
					{#if before !== null}
						<a href={resolvePage(null)}>{m.console_record_newest()}</a>
					{/if}
					{#if records.page.nextBefore !== null}
						<a href={resolvePage(records.page.nextBefore)}>{m.console_record_older()}</a>
					{/if}
				</HistoryPagination>
			{/if}
		</div>
	{/if}
</ConsolePanel>

<style>
	.records {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.status {
		color: var(--color-text-muted);
	}
</style>
