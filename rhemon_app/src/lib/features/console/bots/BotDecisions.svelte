<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import PanelSection from '../PanelSection.svelte';
	import type { BotDecision } from './api.ts';
	import { describeCapability, describeDecision } from './labels.ts';

	interface Props {
		decisions: readonly BotDecision[];
	}

	let { decisions }: Props = $props();
</script>

<PanelSection title={m.console_bots_decisions()} description={m.console_bots_decisions_text()}>
	{#if decisions.length === 0}
		<p class="note">{m.console_bots_decisions_none()}</p>
	{:else}
		<div class="table">
			<table>
				<thead>
					<tr>
						<th scope="col">{m.console_bots_capability()}</th>
						<th scope="col">{m.console_bots_request_decision()}</th>
						<th scope="col">{m.console_bots_decided()}</th>
						<th scope="col">{m.console_bots_decided_by()}</th>
						<th scope="col">{m.console_bots_decision_note()}</th>
					</tr>
				</thead>
				<tbody>
					{#each decisions as decision (decision.id)}
						<tr>
							<th scope="row">{describeCapability(decision.capability)}</th>
							<td>{describeDecision(decision.decision)}</td>
							<td>{formatRecordTime(decision.decidedAt)}</td>
							<td>
								{#if decision.decidedBy}
									<ProfileLink username={decision.decidedBy.username} />
								{:else}
									{m.console_bots_unknown_account()}
								{/if}
							</td>
							<td class="text" dir="auto">{decision.note ?? ''}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</PanelSection>

<style>
	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.table {
		overflow-x: auto;
	}

	table {
		inline-size: 100%;
		border-collapse: collapse;
		font-size: var(--font-size-sm);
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

	.text {
		min-inline-size: var(--size-settings-label);
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
</style>
