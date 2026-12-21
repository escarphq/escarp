<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatDateTime } from '#lib/features/account-settings/format.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { describeEventKind, describeEventValue } from './labels.ts';
	import ReportStatusBadge from './ReportStatusBadge.svelte';
	import type { ReportCase, ReportCaseEvent } from './types.ts';

	interface Props {
		reportCase: ReportCase;
		events: readonly ReportCaseEvent[];
	}

	let { reportCase, events }: Props = $props();

	function describeActor(event: ReportCaseEvent): string | null {
		if (event.actorUsername) return event.actorUsername;
		return event.kind === 'received' ? null : m.console_reports_actor_unknown();
	}

	function describeAssignee(event: ReportCaseEvent): string | null {
		if (event.assignedId === null) return null;
		return event.assignedId === reportCase.assignedId && reportCase.assignedUsername
			? reportCase.assignedUsername
			: m.console_reports_assignee_other();
	}
</script>

<ol>
	{#each events as event (event.id)}
		{@const actor = describeActor(event)}
		{@const assignee = describeAssignee(event)}
		<li>
			<p class="heading">
				<strong>{describeEventKind(event.kind)}</strong>
				<span class="meta">
					<time datetime={event.createdAt}>{formatDateTime(event.createdAt)}</time>
					{#if actor}
						{m.console_reports_event_by({ actor })}
					{/if}
				</span>
			</p>
			<p class="state">
				{m.console_reports_event_status_after()}
				<ReportStatusBadge status={event.statusAfter} />
				{#if event.urgency}
					<span>
						{m.console_reports_event_urgency({
							urgency: describeEventValue('urgency', event.urgency)
						})}
					</span>
				{/if}
				{#if event.decision}
					<span>
						{m.console_reports_event_decision({
							decision: describeEventValue('decision', event.decision)
						})}
					</span>
				{/if}
				{#if assignee}
					<span>{m.console_reports_event_assignee({ assignee })}</span>
				{/if}
			</p>
			{#if event.note}
				<p class="note" dir="auto">{event.note}</p>
			{:else if event.hasNote}
				<p class="meta">{m.console_reports_event_note_deleted()}</p>
			{/if}
		</li>
	{/each}
</ol>

<style>
	ol {
		display: grid;
		margin: 0;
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

	.heading {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		align-items: baseline;
	}

	.meta {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.state {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
		align-items: center;
		font-size: var(--font-size-sm);
	}

	.note {
		max-inline-size: var(--measure-reading);
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-border);
		white-space: pre-wrap;
		overflow-wrap: anywhere;
		line-height: var(--line-height-normal);
	}
</style>
