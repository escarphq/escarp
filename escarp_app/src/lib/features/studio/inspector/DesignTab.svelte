<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import MousePointer2 from '@lucide/svelte/icons/mouse-pointer-2';
	import type { KnownNodeType } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import AlignmentBar from './AlignmentBar.svelte';
	import ArtboardSection from './ArtboardSection.svelte';
	import EmptyHint from './EmptyHint.svelte';
	import FillSection from './FillSection.svelte';
	import LayerOrderButtons from './LayerOrderButtons.svelte';
	import PlannedStyleSections from './PlannedStyleSections.svelte';
	import ResponsiveSection from './ResponsiveSection.svelte';
	import SelectionHeader from './SelectionHeader.svelte';
	import TransformSection from './TransformSection.svelte';

	const TEXT_BEARING_TYPES: ReadonlySet<string> = new Set<KnownNodeType>([
		'heading',
		'text',
		'figure',
		'facts'
	]);

	const session = getStudioSession();
	const { editor } = session;

	const ids = $derived(editor.selectedIds);
	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const allShapes = $derived(nodes.every((node) => node.type === 'shape'));
	const textBearing = $derived(nodes.some((node) => TEXT_BEARING_TYPES.has(node.type)));
</script>

{#if ids.length === 0}
	<ArtboardSection />
	<EmptyHint
		icon={MousePointer2}
		title="No selection"
		text="Select an element on the canvas to edit its position, size and appearance."
	/>
{:else}
	<SelectionHeader {nodes}>
		{#snippet actions()}
			<LayerOrderButtons />
		{/snippet}
	</SelectionHeader>
	<AlignmentBar />
	<TransformSection {ids} />
	{#if allShapes}
		<FillSection {ids} />
	{/if}
	<PlannedStyleSections {textBearing} />
	<ResponsiveSection {nodes} />
{/if}
