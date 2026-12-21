<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { EXTENDED_REPORT_API } from './extended-api.ts';
	import { describeLoadFailure } from './failures.ts';
	import {
		buildPageSearch,
		hasActiveFilters,
		NO_FILTERS,
		readReportFilters,
		type ReportFilters
	} from './filters.ts';
	import ReportCaseRows from './ReportCaseRows.svelte';
	import ReportFilterBar from './ReportFilterBar.svelte';
	import { ReportList } from './report-list.svelte.ts';

	interface Props {
		search: string;
		onsearch: (search: string) => void;
		extended?: boolean;
	}

	let { search, onsearch, extended = EXTENDED_REPORT_API }: Props = $props();

	const list = new ReportList();
	const filters = $derived(readReportFilters(search, extended));
	const failure = $derived(list.failure ? describeLoadFailure(list.failure) : null);
	const moreFailure = $derived(list.moreFailure ? describeLoadFailure(list.moreFailure) : null);

	$effect(() => {
		void list.load(filters, extended);
	});

	onDestroy(() => list.stop());

	function applyFilters(next: ReportFilters) {
		onsearch(buildPageSearch(next, extended));
	}
</script>

<ConsolePanel title={m.console_reports_title()} description={m.console_reports_description()}>
	<ReportFilterBar {filters} {extended} onchange={applyFilters} />
	<div class="results" aria-busy={list.status === 'loading'}>
		{#if list.status === 'loading'}
			<p class="state" role="status">{m.console_reports_loading()}</p>
		{:else if failure?.kind === 'forbidden'}
			<Notice title={m.console_denied_title()}>{m.console_denied_text()}</Notice>
		{:else if failure}
			<LoadFailure
				title={m.console_reports_load_failed()}
				message={failure.message}
				onretry={() => void list.load(filters, extended)}
			/>
		{:else if list.cases.length === 0}
			<div class="state" role="status">
				<p>
					{hasActiveFilters(filters)
						? m.console_reports_empty_filtered()
						: m.console_reports_empty()}
				</p>
				{#if hasActiveFilters(filters)}
					<div>
						<Button onclick={() => applyFilters(NO_FILTERS)}>
							{m.console_reports_filter_reset()}
						</Button>
					</div>
				{/if}
			</div>
		{:else}
			<p class="count" role="status">{m.console_reports_count({ count: list.cases.length })}</p>
			<ReportCaseRows cases={list.cases} />
			{#if moreFailure}
				<LoadFailure
					title={m.console_reports_load_more_failed()}
					message={moreFailure.message}
					onretry={() => void list.loadMore()}
				/>
			{/if}
			{#if list.nextCursor !== null && !moreFailure}
				<div>
					<Button pending={list.loadingMore} onclick={() => void list.loadMore()}>
						{list.loadingMore ? m.console_reports_loading_more() : m.console_reports_load_more()}
					</Button>
				</div>
			{/if}
		{/if}
	</div>
</ConsolePanel>

<style>
	.results {
		display: grid;
		gap: var(--space-4);
		align-content: start;
	}

	.results > :global(*) {
		min-inline-size: 0;
	}

	.state,
	.count {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.state {
		display: grid;
		gap: var(--space-3);
	}
</style>
