<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onDestroy, tick } from 'svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import { listAllowedActions } from './actions.ts';
	import CaseFileDeletion from './CaseFileDeletion.svelte';
	import { EXTENDED_REPORT_API } from './extended-api.ts';
	import { describeLoadFailure } from './failures.ts';
	import { isCaseReference } from './links.ts';
	import ReportActionForm from './ReportActionForm.svelte';
	import ReportCaseFileView from './ReportCaseFileView.svelte';
	import ReportCaseHeaderActions from './ReportCaseHeaderActions.svelte';
	import ReportCaseSummary from './ReportCaseSummary.svelte';
	import { ReportDetail } from './report-detail.svelte.ts';
	import ReportEventHistory from './ReportEventHistory.svelte';
	import type { ReportEventRequest } from './api.ts';

	interface Props {
		reference: string;
		extended?: boolean;
		instanceOrigin?: string;
	}

	let {
		reference,
		extended = EXTENDED_REPORT_API,
		instanceOrigin = location.origin
	}: Props = $props();

	const detail = new ReportDetail();
	const valid = $derived(isCaseReference(reference));
	const failure = $derived(
		!valid
			? describeLoadFailure({
					kind: 'error',
					status: 404,
					code: 'not_found',
					retryAfterSeconds: null
				})
			: detail.failure
				? describeLoadFailure(detail.failure)
				: null
	);
	const allowedActions = $derived(
		detail.detail
			? listAllowedActions(detail.detail.case.status, detail.detail.case.caseFileDeletedAt !== null)
			: []
	);

	let announcement = $state<string | null>(null);
	let outdated = $state<string | null>(null);
	let announcementElement = $state<HTMLElement>();

	$effect(() => {
		announcement = null;
		outdated = null;
		if (valid) void detail.load(reference);
	});

	onDestroy(() => detail.stop());

	async function announce(message: string) {
		outdated = null;
		announcement = message;
		await tick();
		announcementElement?.focus();
	}

	async function explainOutdated(message: string) {
		announcement = null;
		outdated = message;
		await detail.reload(reference);
	}

	const send = (request: ReportEventRequest) => detail.record(reference, request);
	const remove = () => detail.deleteCaseFile(reference);
</script>

<ConsolePanel title={reference} description={m.console_reports_case_description()}>
	{#snippet actions()}
		<ReportCaseHeaderActions />
	{/snippet}
	{#if detail.status === 'loading' && valid}
		<p class="state" role="status">{m.console_reports_case_loading()}</p>
	{:else if failure?.kind === 'forbidden'}
		<Notice title={m.console_denied_title()}>{m.console_denied_text()}</Notice>
	{:else if failure?.kind === 'not-found'}
		<Notice title={m.console_reports_case_not_found_title()}>
			{m.console_reports_case_not_found_text()}
		</Notice>
	{:else if failure}
		<LoadFailure
			title={m.console_reports_case_load_failed()}
			message={failure.message}
			onretry={() => void detail.load(reference)}
		/>
	{:else if detail.detail}
		{@const { case: reportCase, caseFile, events } = detail.detail}
		<p class="audit">{m.console_reports_audit_notice()}</p>
		<div class="announcement" role="status" tabindex="-1" bind:this={announcementElement}>
			{#if announcement}
				<Notice tone="success" title={announcement} />
			{/if}
		</div>
		{#if outdated}
			<div role="alert">
				<Notice tone="danger" title={m.console_reports_outdated_title()}>{outdated}</Notice>
			</div>
		{/if}
		<section aria-labelledby="summary-heading">
			<h3 id="summary-heading">{m.console_reports_section_summary()}</h3>
			<ReportCaseSummary {reportCase} {extended} />
		</section>
		<section aria-labelledby="file-heading">
			<h3 id="file-heading">{m.console_reports_section_file()}</h3>
			<ReportCaseFileView {caseFile} deletedAt={reportCase.caseFileDeletedAt} {instanceOrigin} />
		</section>
		<section aria-labelledby="actions-heading">
			<h3 id="actions-heading">{m.console_reports_section_actions()}</h3>
			{#if allowedActions.length === 0}
				<p class="state">{m.console_reports_no_actions()}</p>
			{:else}
				<div class="forms">
					{#each allowedActions as action (action.kind)}
						<ReportActionForm
							{action}
							{reportCase}
							{extended}
							{send}
							onrecorded={announce}
							onoutdated={explainOutdated}
						/>
					{/each}
				</div>
			{/if}
		</section>
		{#if caseFile}
			<section aria-labelledby="delete-heading">
				<h3 id="delete-heading">{m.console_reports_section_delete()}</h3>
				<CaseFileDeletion
					{remove}
					ondeleted={() => announce(m.console_reports_delete_done())}
					onoutdated={explainOutdated}
				/>
			</section>
		{/if}
		<section aria-labelledby="history-heading">
			<h3 id="history-heading">{m.console_reports_section_history()}</h3>
			<ReportEventHistory {reportCase} {events} />
		</section>
	{/if}
</ConsolePanel>

<style>
	section {
		display: grid;
		gap: var(--space-3);
		align-content: start;
	}

	h3 {
		font-size: var(--font-size-lg);
	}

	.state,
	.audit {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.announcement:empty {
		display: none;
	}

	.announcement:focus-visible {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--space-1);
	}

	.forms {
		display: grid;
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
