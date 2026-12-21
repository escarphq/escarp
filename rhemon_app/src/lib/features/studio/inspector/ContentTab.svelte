<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Boxes from '@lucide/svelte/icons/boxes';
	import FileQuestionMark from '@lucide/svelte/icons/file-question-mark';
	import Shapes from '@lucide/svelte/icons/shapes';
	import TextCursorInput from '@lucide/svelte/icons/text-cursor-input';
	import ConnectorContent from '../connectors/ConnectorContent.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ChartContent from '../charts/ChartContent.svelte';
	import FactsContent from '../facts/FactsContent.svelte';
	import CaptionSection from './CaptionSection.svelte';
	import CitationsSection from './CitationsSection.svelte';
	import EmptyHint from './EmptyHint.svelte';
	import FigureContent from './FigureContent.svelte';
	import FormulaContent from './FormulaContent.svelte';
	import InspectorNotice from './InspectorNotice.svelte';
	import IssuesSection from './IssuesSection.svelte';
	import { listPlannedContent } from './planned.ts';
	import PathContent from './PathContent.svelte';
	import PlannedSection from './PlannedSection.svelte';
	import { resolveSelectionKind } from './selection-kind.ts';
	import SelectionHeader from './SelectionHeader.svelte';
	import StructureSection from './StructureSection.svelte';
	import TableContent from './TableContent.svelte';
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
		title={m.studio_content_none_title()}
		text={m.studio_content_none_text()}
	/>
{:else if id === undefined || node === undefined}
	<EmptyHint
		icon={Boxes}
		title={m.studio_content_many_title({ count: ids.length })}
		text={m.studio_content_many_text()}
	/>
	<IssuesSection {ids} />
{:else}
	<SelectionHeader nodes={[node]} document={editor.document} />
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
		<FactsContent {id} {node} />
		<CitationsSection {node} hideWhenEmpty />
		<StructureSection {id} />
	{:else if kind === 'formula'}
		<FormulaContent {id} {node} />
		<CitationsSection {node} hideWhenEmpty />
		<StructureSection {id} />
	{:else if kind === 'chart'}
		<ChartContent
			{id}
			{node}
			store={editor.store}
			bind:dataOpen={
				() => session.chartDataId === id, (open) => (session.chartDataId = open ? id : undefined)
			}
		/>
		<CaptionSection {id} {node} note={m.studio_chart_source_hint()} />
		<CitationsSection {node} />
		<StructureSection {id} />
	{:else if kind === 'table'}
		<TableContent {id} {node} />
		<CitationsSection {node} hideWhenEmpty />
		<StructureSection {id} />
	{:else if kind === 'path'}
		<PathContent {id} {node} />
		<StructureSection {id} />
	{:else if kind === 'connector'}
		<ConnectorContent {id} {node} store={editor.store} />
		<StructureSection {id} />
	{:else if kind === 'shape'}
		<InspectorNotice
			icon={Shapes}
			title={m.studio_content_decorative_title()}
			text={m.studio_content_decorative_text()}
		/>
	{:else}
		<InspectorNotice
			icon={FileQuestionMark}
			title={m.studio_content_preserved_title()}
			text={m.studio_content_preserved_text()}
		/>
	{/if}
	<IssuesSection ids={[id]} />
	<PlannedSection features={listPlannedContent(kind)} />
{/if}
