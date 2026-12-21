<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatDateTime } from '#lib/features/account-settings/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { listAffectedKinds } from './action-request.ts';
	import {
		describeAffectedKind,
		describeCategory,
		describeDecision,
		describeTargetType,
		describeUrgency
	} from './labels.ts';
	import { resolveArticleIdPath } from './links.ts';
	import ReportStatusBadge from './ReportStatusBadge.svelte';
	import type { ReportCase } from './types.ts';

	interface Props {
		reportCase: ReportCase;
		extended: boolean;
	}

	let { reportCase, extended }: Props = $props();

	const affectedKinds = $derived(
		listAffectedKinds(extended).filter((kind) => reportCase.affected[kind].length > 0)
	);
	const stamps = $derived(
		[
			[m.console_reports_stamp_received(), reportCase.receivedAt],
			[m.console_reports_stamp_acknowledged(), reportCase.acknowledgedAt],
			[m.console_reports_stamp_assessed(), reportCase.assessedAt],
			[m.console_reports_stamp_decided(), reportCase.decidedAt],
			[m.console_reports_stamp_closed(), reportCase.closedAt]
		].filter((stamp): stamp is [string, string] => stamp[1] !== null)
	);
</script>

{#snippet identifier(kind: string, id: string)}
	{#if kind === 'articles' || kind === 'article'}
		<a href={resolveArticleIdPath(id)}><code>{id}</code></a>
	{:else}
		<code>{id}</code>
	{/if}
{/snippet}

<dl>
	<div>
		<dt>{m.console_reports_column_status()}</dt>
		<dd><ReportStatusBadge status={reportCase.status} /></dd>
	</div>
	<div>
		<dt>{m.console_reports_column_urgency()}</dt>
		<dd>{describeUrgency(reportCase.urgency)}</dd>
	</div>
	<div>
		<dt>{m.console_reports_column_category()}</dt>
		<dd>{describeCategory(reportCase.category)}</dd>
	</div>
	<div>
		<dt>{m.console_reports_column_assigned()}</dt>
		<dd>{reportCase.assignedUsername ?? m.console_reports_unassigned()}</dd>
	</div>
	{#if reportCase.decision}
		<div>
			<dt>{m.console_reports_field_decision()}</dt>
			<dd>{describeDecision(reportCase.decision)}</dd>
		</div>
	{/if}
	{#if reportCase.target}
		<div>
			<dt>{m.console_reports_summary_target()}</dt>
			<dd>
				{describeTargetType(reportCase.target.type)}
				{@render identifier(reportCase.target.type, reportCase.target.id)}
			</dd>
		</div>
	{/if}
	{#each stamps as [label, timestamp] (label)}
		<div>
			<dt>{label}</dt>
			<dd><time datetime={timestamp}>{formatDateTime(timestamp)}</time></dd>
		</div>
	{/each}
	{#each affectedKinds as kind (kind)}
		<div class="wide">
			<dt>{m.console_reports_summary_affected({ kind: describeAffectedKind(kind) })}</dt>
			<dd>
				<ul>
					{#each reportCase.affected[kind] as id (id)}
						<li>{@render identifier(kind, id)}</li>
					{/each}
				</ul>
			</dd>
		</div>
	{/each}
</dl>

<style>
	dl {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr));
		gap: var(--space-3) var(--space-5);
		margin: 0;
	}

	.wide {
		grid-column: 1 / -1;
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}

	ul {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		list-style: none;
	}
</style>
