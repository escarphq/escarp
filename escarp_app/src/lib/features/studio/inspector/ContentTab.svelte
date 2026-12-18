<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Boxes from '@lucide/svelte/icons/boxes';
	import TextCursorInput from '@lucide/svelte/icons/text-cursor-input';
	import { deriveHeadingLevels } from '#lib/features/documents/headings.ts';
	import { isKnownNode } from '#lib/features/documents/tree.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import EmptyHint from './EmptyHint.svelte';
	import FactsPreview from './FactsPreview.svelte';
	import FigureContent from './FigureContent.svelte';
	import SelectionHeader from './SelectionHeader.svelte';
	import TextPreview from './TextPreview.svelte';

	const session = getStudioSession();
	const { editor } = session;

	const BINDING_REASON = 'Arrives with structured datasets.';
	const NO_DATASETS: readonly { value: string; label: string }[] = [];

	const ids = $derived(editor.selectedIds);
	const id = $derived(ids.length === 1 ? ids[0] : undefined);
	const node = $derived(id === undefined ? undefined : editor.document.nodes[id]);
	const level = $derived(
		node?.type === 'heading' && id !== undefined
			? deriveHeadingLevels(editor.document, editor.tree).get(id)
			: undefined
	);
</script>

{#if ids.length === 0}
	<EmptyHint
		icon={TextCursorInput}
		title="No selection"
		text="Select an element to see its content, alternative text and captions."
	/>
{:else if id === undefined || node === undefined}
	<EmptyHint
		icon={Boxes}
		title="{ids.length} elements selected"
		text="Select a single element to edit its content."
	/>
{:else}
	<SelectionHeader nodes={[node]} />
	{#if node.type === 'figure'}
		<FigureContent {id} {node} />
	{:else if node.type === 'heading' || node.type === 'text'}
		<TextPreview {node} {level} />
	{:else if node.type === 'facts'}
		<FactsPreview {node} />
	{:else if node.type === 'shape'}
		<p class="message">
			Shapes are decorative. They have no content and stay outside the reading order.
		</p>
	{:else if !isKnownNode(node)}
		<p class="message">
			This element type is unknown to this version of Studio. It is preserved unchanged.
		</p>
	{/if}
	{#if node.type !== 'shape'}
		<PanelSection
			title="Data bindings"
			open={false}
			note="Bindings to datasets with source, date and unit arrive with structured data. Values are then referenced instead of copied into text."
		>
			<SelectField
				label="Dataset"
				options={NO_DATASETS}
				value={undefined}
				placeholder="No datasets"
				disabled
				reason={BINDING_REASON}
			/>
		</PanelSection>
	{/if}
{/if}

<style>
	.message {
		padding: var(--studio-gap-5);
		border-block-end: 1px solid var(--studio-border);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
