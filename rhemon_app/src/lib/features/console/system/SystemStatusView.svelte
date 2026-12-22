<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import StateMark from '../StateMark.svelte';
	import type { SystemStatus } from './api.ts';
	import { describeQueue, describeSystemState, formatCount, formatDuration } from './labels.ts';

	interface Props {
		status: SystemStatus;
	}

	let { status }: Props = $props();

	const hasUncountedQueues = $derived(status.queues.some(({ pending }) => pending === null));
</script>

{#snippet state(value: string)}
	{@const described = describeSystemState(value)}
	<StateMark label={described.label} emphasized={described.tone === 'attention'} />
{/snippet}

{#snippet notReported()}
	<span aria-hidden="true">—</span>
	<span class="visually-hidden">{m.console_system_not_reported()}</span>
{/snippet}

<div class="status">
	<p class="checked">
		{m.console_system_checked({ time: formatRecordTime(status.checkedAt) })}
	</p>
	<dl>
		<div>
			<dt>{m.console_system_database()}</dt>
			<dd>{@render state(status.databaseState)}</dd>
		</div>
		<div>
			<dt>{m.console_system_search()}</dt>
			<dd>
				{@render state(status.search.state)}
				{#if status.search.lagSeconds !== null}
					<span class="detail">
						{m.console_system_search_lag({ duration: formatDuration(status.search.lagSeconds) })}
					</span>
				{/if}
			</dd>
		</div>
		<div>
			<dt>{m.console_system_register()}</dt>
			<dd>{@render state(status.registerState)}</dd>
		</div>
	</dl>
	<div class="table">
		<table>
			<caption>{m.console_system_queues()}</caption>
			<thead>
				<tr>
					<th scope="col">{m.console_system_queue()}</th>
					<th scope="col">{m.console_system_pending()}</th>
					<th scope="col">{m.console_system_oldest()}</th>
					<th scope="col">{m.console_system_state()}</th>
				</tr>
			</thead>
			<tbody>
				{#each status.queues as queue (queue.name)}
					<tr>
						<th scope="row">{describeQueue(queue.name)}</th>
						<td>
							{#if queue.pending === null}
								{@render notReported()}
							{:else}
								{formatCount(queue.pending)}
							{/if}
						</td>
						<td>
							{#if queue.pending === null}
								{@render notReported()}
							{:else if queue.oldestAgeSeconds === null}
								{m.console_system_none_due()}
							{:else}
								{formatDuration(queue.oldestAgeSeconds)}
							{/if}
						</td>
						<td>{@render state(queue.state)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{#if hasUncountedQueues}
		<p class="note">{m.console_system_email_note()}</p>
	{/if}
</div>

<style>
	.status {
		display: grid;
		gap: var(--space-4);
	}

	.status > * {
		min-inline-size: 0;
	}

	.checked,
	.note,
	.detail {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl {
		display: grid;
		gap: var(--space-2);
		margin: 0;
	}

	dl > div {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
	}

	dt {
		min-inline-size: var(--size-settings-label);
		font-weight: var(--font-weight-medium);
	}

	dd {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-2);
		margin: 0;
	}

	.table {
		overflow-x: auto;
	}

	table {
		inline-size: 100%;
		border-collapse: collapse;
		font-size: var(--font-size-sm);
	}

	caption {
		margin-block-end: var(--space-2);
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
		text-align: start;
	}

	th,
	td {
		padding: var(--space-2) var(--space-3) var(--space-2) 0;
		border-block-end: var(--border-width-thin) solid var(--color-border);
		text-align: start;
		vertical-align: baseline;
	}

	thead th {
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
	}

	tbody th {
		font-weight: var(--font-weight-medium);
	}
</style>
