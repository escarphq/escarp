<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { hasInlineContent } from '#lib/features/documents/content.ts';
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
	<div class="simple-element facts" role="group" aria-label={m.studio_element_facts()}>
		<p class="simple-element-title">{m.studio_element_facts()}</p>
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
			<button
				type="button"
				class="simple-action"
				data-add-fact
				onclick={() => void simple.addFact(row.id)}
			>
				<Plus class="studio-icon" aria-hidden="true" />{m.simple_facts_add()}
			</button>
		</div>
	</div>
</EditorRowFrame>

<style>
	.facts {
		gap: var(--space-1);
	}

	.empty {
		color: var(--color-text-muted);
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: minmax(0, 2fr) minmax(0, 3fr) auto;
		align-items: center;
		gap: var(--space-1) var(--space-4);
		padding-block: var(--space-1);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.fact-actions {
		--studio-control-height-sm: 1.75rem;

		display: flex;
	}

	@media (width < 40rem) {
		li {
			grid-template-columns: minmax(0, 1fr) auto;
		}

		li > :global(.fact-value) {
			grid-row: 2;
			grid-column: 1;
		}

		.fact-actions {
			grid-row: 1 / 3;
			grid-column: 2;
		}
	}

	@media (hover: hover) {
		.fact-actions {
			opacity: 0;
			transition: opacity var(--duration-fast) var(--easing-standard);
		}

		li:hover .fact-actions,
		li:focus-within .fact-actions {
			opacity: 1;
		}
	}

	@media (pointer: coarse) {
		.fact-actions {
			--studio-control-height-sm: var(--size-control-sm);
		}
	}
</style>
