<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import MousePointer2 from '@lucide/svelte/icons/mouse-pointer-2';
	import { isConnector } from '../connectors/connections.ts';
	import ConnectorDesign from '../connectors/ConnectorDesign.svelte';
	import ConnectorEnds from '../connectors/ConnectorEnds.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ChartDesign from '../charts/ChartDesign.svelte';
	import BackgroundSection from '../style/BackgroundSection.svelte';
	import StyleSections from '../style/StyleSections.svelte';
	import StylePresetSection from '../style-presets/StylePresetSection.svelte';
	import AlignmentBar from './AlignmentBar.svelte';
	import ArtboardSection from './ArtboardSection.svelte';
	import DrawingSettings from './DrawingSettings.svelte';
	import EmptyHint from './EmptyHint.svelte';
	import FigureImageSection from './FigureImageSection.svelte';
	import FillSection from './FillSection.svelte';
	import ColumnGridSection from './ColumnGridSection.svelte';
	import GroupLayoutSection from './GroupLayoutSection.svelte';
	import IssuesSection from './IssuesSection.svelte';
	import LayerOrderButtons from './LayerOrderButtons.svelte';
	import PathDesign from './PathDesign.svelte';
	import ResponsiveSection from './ResponsiveSection.svelte';
	import { resolveSelectionKind } from './selection-kind.ts';
	import SelectionHeader from './SelectionHeader.svelte';
	import ShapeKindSection from './ShapeKindSection.svelte';
	import TableDesign from './TableDesign.svelte';
	import TransformSection from './TransformSection.svelte';

	const session = getStudioSession();
	const { editor, drawing } = session;

	const ids = $derived(editor.selectedIds);
	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const placed = $derived(nodes.filter((node) => !isConnector(node)));
	const kind = $derived(resolveSelectionKind(nodes));
</script>

{#if ids.length === 0 && drawing.tool}
	<DrawingSettings tool={drawing.tool} />
{:else if ids.length === 0}
	<EmptyHint
		icon={MousePointer2}
		title={m.studio_content_none_title()}
		text={m.studio_design_none_text()}
	/>
	<ArtboardSection />
	{#if editor.tree.root !== undefined}
		<BackgroundSection
			ids={[editor.tree.root]}
			title={session.profile
				? m.studio_style_page_background()
				: m.studio_style_article_background()}
		/>
	{/if}
{:else}
	<SelectionHeader {nodes} document={editor.document}>
		{#snippet actions()}
			<LayerOrderButtons />
		{/snippet}
	</SelectionHeader>
	<StylePresetSection />
	{#if kind === 'connector'}
		{#if ids.length === 1}
			<ConnectorEnds id={ids[0]} />
		{/if}
		<ConnectorDesign {ids} store={editor.store} />
	{:else}
		<AlignmentBar />
		<TransformSection {ids} />
	{/if}
	{#if kind === 'shape'}
		<ShapeKindSection {ids} />
		<FillSection {ids} />
	{:else if kind === 'path'}
		<PathDesign {ids} />
	{:else if kind === 'figure' && nodes.length === 1}
		<FigureImageSection id={ids[0]} node={nodes[0]} />
	{:else if kind === 'chart' && ids.length === 1}
		{#key ids[0]}
			<ChartDesign id={ids[0]} node={nodes[0]} store={editor.store} />
		{/key}
	{:else if kind === 'table' && ids.length === 1}
		<TableDesign id={ids[0]} />
	{:else if kind === 'group' && ids.length === 1}
		<GroupLayoutSection id={ids[0]} />
		<ColumnGridSection id={ids[0]} />
	{/if}
	<StyleSections {ids} />
	{#if placed.length > 0}
		<ResponsiveSection nodes={placed} />
	{/if}
	<IssuesSection {ids} />
{/if}
