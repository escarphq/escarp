<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import Plus from '@lucide/svelte/icons/plus';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { tick } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		readFactEntries,
		type FactDirection,
		type FactPart
	} from '#lib/features/documents/facts.ts';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import { addFact, moveFact, removeFact } from './fact-actions.ts';
	import FactField from './FactField.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	const PARTS: readonly FactPart[] = ['label', 'value'];

	let { id, node }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	let root: HTMLElement | undefined = $state();

	const entries = $derived(readFactEntries(node));
	const locked = $derived(editor.readerPreview);

	async function focusWithin(selector: string | undefined) {
		await tick();
		const target = selector === undefined ? null : root?.querySelector<HTMLElement>(selector);
		(target ?? root?.querySelector<HTMLElement>('[data-add-fact-entry]'))?.focus();
	}

	function selectEntry(entryId: string): string {
		return `[data-fact-entry="${CSS.escape(entryId)}"]`;
	}

	async function add() {
		session.finishTextEdit();
		const entryId = addFact(editor.store, id, generateUuidV7);
		if (entryId === undefined) return;
		await tick();
		session.startFactEdit(id, entryId, 'label');
	}

	function remove(index: number) {
		session.finishTextEdit();
		const entry = entries[index];
		const neighbour = entries[index + 1] ?? entries[index - 1];
		if (!entry || !removeFact(editor.store, id, entry.id)) return;
		void focusWithin(neighbour && `${selectEntry(neighbour.id)}[data-fact-part="label"]`);
	}

	function move(entryId: string, direction: FactDirection) {
		session.finishTextEdit();
		if (!moveFact(editor.store, id, entryId, direction)) return;
		void focusWithin(`${selectEntry(entryId)}[data-fact-move="${direction}"]`);
	}
</script>

<PanelSection
	title={m.studio_facts_entries()}
	badge={entries.length > 0 ? entries.length : undefined}
>
	<div class="facts" bind:this={root}>
		{#if entries.length === 0}
			<p class="note">{m.studio_facts_none()}</p>
		{:else}
			<ol class="entries">
				{#each entries as entry, index (entry.id)}
					<li class="entry">
						<div class="fields">
							{#each PARTS as part (part)}
								<FactField
									{id}
									{entry}
									{part}
									position={index + 1}
									onreturn={() =>
										void focusWithin(`${selectEntry(entry.id)}[data-fact-part="${part}"]`)}
								/>
							{/each}
						</div>
						<div class="actions">
							<IconButton
								icon={ArrowUp}
								size="sm"
								placement="left"
								label={m.studio_facts_move_up({ position: index + 1 })}
								data-fact-entry={entry.id}
								data-fact-move="up"
								disabled={locked || index === 0}
								onclick={() => move(entry.id, 'up')}
							/>
							<IconButton
								icon={ArrowDown}
								size="sm"
								placement="left"
								label={m.studio_facts_move_down({ position: index + 1 })}
								data-fact-entry={entry.id}
								data-fact-move="down"
								disabled={locked || index === entries.length - 1}
								onclick={() => move(entry.id, 'down')}
							/>
							<IconButton
								icon={Trash2}
								size="sm"
								placement="left"
								label={m.studio_facts_remove({ position: index + 1 })}
								disabled={locked}
								onclick={() => remove(index)}
							/>
						</div>
					</li>
				{/each}
			</ol>
		{/if}
		<ActionButton data-add-fact-entry disabled={locked} onclick={() => void add()}>
			<span class="add"><Plus class="studio-icon" aria-hidden="true" />{m.studio_facts_add()}</span>
		</ActionButton>
	</div>
</PanelSection>

<style>
	.facts {
		display: grid;
		gap: var(--studio-gap-4);
		justify-items: start;
	}

	.entries {
		justify-self: stretch;
		display: grid;
		gap: var(--studio-gap-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.entry {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		align-items: start;
		gap: var(--studio-gap-3);
	}

	.entry + .entry {
		padding-block-start: var(--studio-gap-4);
		border-block-start: 1px solid var(--studio-border);
	}

	.fields {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--studio-gap-2);
	}

	.actions {
		display: grid;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.add {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
	}
</style>
