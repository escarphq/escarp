<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Boxes from '@lucide/svelte/icons/boxes';
	import FileQuestionMark from '@lucide/svelte/icons/file-question-mark';
	import Shapes from '@lucide/svelte/icons/shapes';
	import TextCursorInput from '@lucide/svelte/icons/text-cursor-input';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import CitationsSection from './CitationsSection.svelte';
	import EmptyHint from './EmptyHint.svelte';
	import FactsPreview from './FactsPreview.svelte';
	import FigureContent from './FigureContent.svelte';
	import InspectorNotice from './InspectorNotice.svelte';
	import IssuesSection from './IssuesSection.svelte';
	import { listPlannedContent } from './planned.ts';
	import PathContent from './PathContent.svelte';
	import PlannedSection from './PlannedSection.svelte';
	import { resolveSelectionKind } from './selection-kind.ts';
	import SelectionHeader from './SelectionHeader.svelte';
	import StructureSection from './StructureSection.svelte';
	import TextSection from './TextSection.svelte';

	const session = getStudioSession();
	const { editor } = session;

	const ids = $derived(editor.selectedIds);
	const id = $derived(ids.length === 1 ? ids[0] : undefined);
	const node = $derived(id === undefined ? undefined : editor.document.nodes[id]);
	const kind = $derived(node === undefined ? 'mixed' : resolveSelectionKind([node]));
</script>

{#if ids.length === 0}
	<EmptyHint
		icon={TextCursorInput}
		title="No selection"
		text="Select an element to see its text, sources, accessibility and structure."
	/>
{:else if id === undefined || node === undefined}
	<EmptyHint
		icon={Boxes}
		title="{ids.length} elements selected"
		text="Select a single element to inspect its content."
	/>
	<IssuesSection {ids} />
{:else}
	<SelectionHeader nodes={[node]} />
	{#if kind === 'figure'}
		<FigureContent {id} {node} />
		<CitationsSection {node} hideWhenEmpty />
		<StructureSection {id} />
	{:else if kind === 'heading'}
		<TextSection {node} />
		<StructureSection {id} />
		<CitationsSection {node} hideWhenEmpty />
	{:else if kind === 'text'}
		<TextSection {node} />
		<CitationsSection {node} />
		<StructureSection {id} />
	{:else if kind === 'facts'}
		<FactsPreview {node} />
		<CitationsSection {node} hideWhenEmpty />
		<StructureSection {id} />
	{:else if kind === 'path'}
		<PathContent {id} {node} />
		<StructureSection {id} />
	{:else if kind === 'shape'}
		<InspectorNotice
			icon={Shapes}
			title="Decorative"
			text="Shapes have no content and stay outside the reading order, so screen readers and the reader mode skip them."
		/>
	{:else}
		<InspectorNotice
			icon={FileQuestionMark}
			title="Preserved"
			text="This element type is unknown to this version of Studio. Studio preserves it unchanged."
		/>
	{/if}
	<IssuesSection ids={[id]} />
	<PlannedSection features={listPlannedContent(kind)} />
{/if}
