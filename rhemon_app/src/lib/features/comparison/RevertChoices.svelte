<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { SvelteSet } from 'svelte/reactivity';
	import { m } from '#lib/paraglide/messages.js';
	import type { Change } from './api.ts';
	import RevertChangeLabel from './RevertChangeLabel.svelte';
	import { describeRevertReason, type RevertConflicts, type RevertPreview } from './revert.ts';

	interface Props {
		preview: RevertPreview;
		changes: readonly Change[];
		language: string;
		selected: SvelteSet<string>;
		conflicts: RevertConflicts;
		error?: string;
		firstInput?: HTMLInputElement;
	}

	let {
		preview,
		changes,
		language,
		selected,
		conflicts,
		error,
		firstInput = $bindable()
	}: Props = $props();

	const id = $props.id();
	const errorId = `${id}-error`;

	const changesById = $derived(new Map(changes.map((change) => [change.id, change])));
	const applicable = $derived(preview.changes.filter(({ status }) => status === 'applicable'));
	const excluded = $derived(preview.changes.filter(({ status }) => status !== 'applicable'));
	const allSelected = $derived(applicable.every((change) => selected.has(change.id)));

	function toggle(changeId: string, checked: boolean) {
		if (checked) selected.add(changeId);
		else selected.delete(changeId);
	}

	function toggleAll(checked: boolean) {
		for (const change of applicable) toggle(change.id, checked);
	}
</script>

{#if applicable.length > 0}
	<fieldset aria-describedby={error ? errorId : undefined}>
		<legend>{m.comparison_revert_choose()}</legend>
		{#if error}
			<p id={errorId} class="error">
				<span class="error-cue">{m.field_error_cue()}</span>
				{error}
			</p>
		{/if}
		<label class="choice all">
			<input
				bind:this={firstInput}
				type="checkbox"
				checked={allSelected}
				indeterminate={!allSelected && selected.size > 0}
				onchange={(event) => toggleAll(event.currentTarget.checked)}
			/>
			<span>{m.comparison_revert_all({ count: applicable.length })}</span>
		</label>
		<ul class="choices">
			{#each applicable as change, index (change.id)}
				{@const conflict = conflicts.has(change.id)}
				<li>
					<label class="choice">
						<input
							type="checkbox"
							name="changes"
							value={change.id}
							checked={selected.has(change.id)}
							aria-describedby={conflict ? `${id}-conflict-${index}` : undefined}
							onchange={(event) => toggle(change.id, event.currentTarget.checked)}
						/>
						<span><RevertChangeLabel change={changesById.get(change.id)} {language} /></span>
					</label>
					{#if conflict}
						<p id="{id}-conflict-{index}" class="error reason">
							{describeRevertReason({
								status: 'conflict',
								reason: conflicts.get(change.id) ?? null
							})}
						</p>
					{/if}
				</li>
			{/each}
		</ul>
	</fieldset>
{/if}
{#if excluded.length > 0}
	<details open={applicable.length === 0}>
		<summary>{m.comparison_revert_excluded({ count: excluded.length })}</summary>
		<ul class="choices">
			{#each excluded as change (change.id)}
				<li>
					<RevertChangeLabel change={changesById.get(change.id)} {language} />
					<p class="reason">{describeRevertReason(change)}</p>
				</li>
			{/each}
		</ul>
	</details>
{/if}

<style>
	fieldset {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: 0;
	}

	legend {
		padding: 0;
		margin-block-end: var(--space-2);
		font-weight: var(--font-weight-semibold);
	}

	.choice {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: start;
		gap: var(--space-3);
		cursor: pointer;
	}

	.all {
		padding-inline: var(--space-3);
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		accent-color: var(--color-accent);
	}

	.choices {
		max-block-size: min(var(--size-change-list), 50dvh);
		margin: 0;
		padding: 0 var(--space-3);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		list-style: none;
		overflow-y: auto;
	}

	li {
		padding-block: var(--space-3);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	summary {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		cursor: pointer;
	}

	details .choices {
		margin-block-start: var(--space-2);
	}

	.reason,
	.error {
		font-size: var(--font-size-sm);
	}

	.reason {
		margin-block-start: var(--space-1);
	}

	.error {
		color: var(--color-danger);
	}

	.error.reason {
		padding-inline-start: calc(var(--size-icon) + var(--space-3));
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}
</style>
