<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import IconButton from '#lib/features/studio/ui/IconButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createCitationLabeler } from './citation-marks.ts';
	import EditableField from './EditableField.svelte';
	import EditorRowFrame from './EditorRowFrame.svelte';
	import type { FactPart } from './fact-field-editor.svelte.ts';
	import { listFactRows } from './facts.ts';
	import type { BlockRow } from './outline.ts';
	import { listBlockActions } from './row-actions.ts';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import StaticInlines from './StaticInlines.svelte';

	interface Props {
		row: BlockRow;
	}

	const PARTS: readonly { part: FactPart; label: () => string }[] = [
		{ part: 'label', label: m.simple_facts_label },
		{ part: 'value', label: m.simple_facts_value }
	];

	let { row }: Props = $props();

	const simple = getSimpleEditor();
	const { session } = simple;

	const facts = $derived(listFactRows(session.document.nodes[row.id].entries));
	const labelCitation = $derived(createCitationLabeler(session.document));
</script>

<EditorRowFrame
	{row}
	actionsLabel={m.simple_row_facts_actions()}
	actions={() => listBlockActions(simple, row)}
>
	<div class="facts" role="group" aria-label={m.studio_element_facts()}>
		<p class="title">{m.studio_element_facts()}</p>
		{#if facts.length === 0}
			<p class="empty">{m.simple_facts_empty()}</p>
		{:else}
			<ul>
				{#each facts as fact, index (fact.id)}
					<li>
						{#each PARTS as { part, label } (part)}
							<EditableField
								target={{ id: row.id, fact: { entryId: fact.id, part } }}
								class="fact-{part}"
								label={label()}
								placeholder={label()}
								empty={!hasInlineContent(fact[part])}
							>
								<StaticInlines content={fact[part]} {labelCitation} />
							</EditableField>
						{/each}
						<div class="fact-actions">
							<IconButton
								icon={ArrowUp}
								size="sm"
								label={m.simple_facts_move_up({ position: index + 1 })}
								disabled={index === 0}
								onclick={() => simple.moveFact(row.id, fact.id, 'up')}
							/>
							<IconButton
								icon={ArrowDown}
								size="sm"
								label={m.simple_facts_move_down({ position: index + 1 })}
								disabled={index === facts.length - 1}
								onclick={() => simple.moveFact(row.id, fact.id, 'down')}
							/>
							<IconButton
								icon={Trash2}
								size="sm"
								label={m.simple_facts_remove({ position: index + 1 })}
								disabled={!fact.removable}
								reason={m.simple_facts_remove_reason()}
								onclick={() => void simple.removeFact(row.id, fact.id)}
							/>
						</div>
					</li>
				{/each}
			</ul>
		{/if}
		<div>
			<ActionButton data-add-fact onclick={() => void simple.addFact(row.id)}>
				<span class="add">
					<Plus class="studio-icon" aria-hidden="true" />{m.simple_facts_add()}
				</span>
			</ActionButton>
		</div>
	</div>
</EditorRowFrame>

<style>
	.facts {
		display: grid;
		gap: var(--space-3);
		padding: var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}

	.title {
		font-weight: var(--font-weight-semibold);
	}

	.empty {
		color: var(--color-text-muted);
	}

	ul {
		display: grid;
		gap: var(--space-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) auto;
		align-items: start;
		gap: var(--space-2) var(--space-3);
		padding-block-end: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.fact-actions {
		display: flex;
	}

	.add {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	@media (width < 40rem) {
		li {
			grid-template-columns: minmax(0, 1fr);
		}

		.fact-actions {
			justify-content: end;
		}
	}
</style>
