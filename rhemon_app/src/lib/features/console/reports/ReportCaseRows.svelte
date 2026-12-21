<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { formatDateTime } from '#lib/features/account-settings/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeCategory, describeUrgency } from './labels.ts';
	import ReportStatusBadge from './ReportStatusBadge.svelte';
	import type { ReportCase } from './types.ts';

	interface Props {
		cases: readonly ReportCase[];
	}

	let { cases }: Props = $props();
</script>

{#snippet reference(reportCase: ReportCase)}
	<a href={resolve('/console/reports/[reference]', { reference: reportCase.reference })}>
		{reportCase.reference}
	</a>
{/snippet}

{#snippet received(reportCase: ReportCase)}
	<time datetime={reportCase.receivedAt}>{formatDateTime(reportCase.receivedAt)}</time>
{/snippet}

{#snippet assignee(reportCase: ReportCase)}
	{reportCase.assignedUsername ?? m.console_reports_unassigned()}
{/snippet}

<div class="rows">
	<table>
		<thead>
			<tr>
				<th scope="col">{m.console_reports_column_reference()}</th>
				<th scope="col">{m.console_reports_column_category()}</th>
				<th scope="col">{m.console_reports_column_urgency()}</th>
				<th scope="col">{m.console_reports_column_status()}</th>
				<th scope="col">{m.console_reports_column_received()}</th>
				<th scope="col">{m.console_reports_column_assigned()}</th>
			</tr>
		</thead>
		<tbody>
			{#each cases as reportCase (reportCase.id)}
				<tr>
					<th scope="row">{@render reference(reportCase)}</th>
					<td>{describeCategory(reportCase.category)}</td>
					<td class={{ urgent: reportCase.urgency === 'urgent' }}>
						{describeUrgency(reportCase.urgency)}
					</td>
					<td><ReportStatusBadge status={reportCase.status} /></td>
					<td>{@render received(reportCase)}</td>
					<td>{@render assignee(reportCase)}</td>
				</tr>
			{/each}
		</tbody>
	</table>
	<ul>
		{#each cases as reportCase (reportCase.id)}
			<li>
				<p class="reference">{@render reference(reportCase)}</p>
				<dl>
					<div>
						<dt>{m.console_reports_column_status()}</dt>
						<dd><ReportStatusBadge status={reportCase.status} /></dd>
					</div>
					<div>
						<dt>{m.console_reports_column_category()}</dt>
						<dd>{describeCategory(reportCase.category)}</dd>
					</div>
					<div>
						<dt>{m.console_reports_column_urgency()}</dt>
						<dd class={{ urgent: reportCase.urgency === 'urgent' }}>
							{describeUrgency(reportCase.urgency)}
						</dd>
					</div>
					<div>
						<dt>{m.console_reports_column_received()}</dt>
						<dd>{@render received(reportCase)}</dd>
					</div>
					<div>
						<dt>{m.console_reports_column_assigned()}</dt>
						<dd>{@render assignee(reportCase)}</dd>
					</div>
				</dl>
			</li>
		{/each}
	</ul>
</div>

<style>
	.rows {
		container-type: inline-size;
	}

	table,
	ul {
		inline-size: 100%;
		margin: 0;
	}

	table {
		display: none;
		border-collapse: collapse;
		font-size: var(--font-size-sm);
	}

	th,
	td {
		padding: var(--space-3) var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		text-align: start;
		vertical-align: baseline;
		overflow-wrap: anywhere;
	}

	thead th {
		border-block-end-color: var(--color-control-border);
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
		white-space: nowrap;
	}

	tbody th {
		font-weight: var(--font-weight-semibold);
		white-space: nowrap;
	}

	ul {
		display: grid;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-2);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.reference {
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	dl {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, 9rem), 1fr));
		gap: var(--space-2) var(--space-4);
		margin: 0;
		font-size: var(--font-size-sm);
	}

	dt {
		color: var(--color-text-muted);
	}

	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}

	.urgent {
		font-weight: var(--font-weight-semibold);
	}

	@container (inline-size >= 44rem) {
		table {
			display: table;
		}

		ul {
			display: none;
		}
	}
</style>
