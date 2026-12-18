<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { ResolvedLayout } from '#lib/features/documents/layout.ts';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import type { LayoutMode } from '../canvas/canvas-editor.svelte.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import BreakpointList from './BreakpointList.svelte';
	import type { BreakpointItem } from './breakpoints.ts';
	import { LAYOUT_MODE_LABELS } from './layout-notes.ts';
	import { INSPECTED_BREAKPOINTS, readLayoutMode } from './placements.ts';

	const session = getStudioSession();
	const { editor } = session;

	const KIND_LABELS = { article: 'Article', profile: 'Profile' } as const;
	const MISSING_TITLE_REASON = 'This document has no title heading.';
	const FORMATTED_TITLE_REASON = 'The title contains formatting. Edit it with the text editor.';

	const document = $derived(session.document);
	const title = $derived(session.title);
	const titleReason = $derived.by(() => {
		if (session.titleHeadingId === undefined) return MISSING_TITLE_REASON;
		return title.editable ? undefined : FORMATTED_TITLE_REASON;
	});
	const kind = $derived(
		session.availableDocuments.find((entry) => entry.slug === session.slug)?.kind ?? 'article'
	);
	const nodeCount = $derived(Object.keys(document.nodes).length);
	const sourceCount = $derived(Object.keys(document.sources).length);

	function describeCanvas(mode: LayoutMode, layout: ResolvedLayout | undefined): string {
		if (!layout) return LAYOUT_MODE_LABELS.flow;
		if (mode === 'inherited') return `Scaled from ${BREAKPOINT_LABELS[layout.source]}`;
		return `${layout.width} × ${layout.height}`;
	}

	const canvasItems: BreakpointItem[] = $derived(
		INSPECTED_BREAKPOINTS.map((breakpoint) => {
			const mode = readLayoutMode(editor.layouts, breakpoint);
			const layout = editor.layouts[breakpoint];
			return {
				breakpoint,
				detail: describeCanvas(mode, layout),
				muted: mode !== 'own'
			};
		})
	);
</script>

<PanelSection title="Document">
	<FieldRow label="Title">
		<TextField
			label="Title"
			value={title.text}
			disabled={titleReason !== undefined}
			reason={titleReason}
			oncommit={(text: string) => session.renameTitle(text)}
		/>
	</FieldRow>
	<dl class="facts">
		<dt>Kind</dt>
		<dd>{KIND_LABELS[kind]}</dd>
		<dt>Schema</dt>
		<dd>Version {document.schema}</dd>
		<dt>Elements</dt>
		<dd>{nodeCount}</dd>
		<dt>Sources</dt>
		<dd>{sourceCount}</dd>
	</dl>
	{#if titleReason}
		<p class="note">{titleReason}</p>
	{/if}
</PanelSection>

<PanelSection
	title="Canvas"
	note="Tablet scales the Desktop layout. Mobile uses reading flow unless it has its own layout."
>
	<BreakpointList
		label="Canvas sizes"
		items={canvasItems}
		active={editor.breakpoint}
		onselect={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
</PanelSection>

<PanelSection title="Reading order">
	<p class="note">
		The layer tree is the reading order for screen readers, search engines and the reader mode.
		Positions and stacking never change it. Heading levels follow the section depth.
	</p>
</PanelSection>

<style>
	.facts {
		display: grid;
		grid-template-columns: var(--studio-field-label-width) minmax(0, 1fr);
		column-gap: var(--studio-gap-4);
		row-gap: var(--studio-gap-3);
		margin: 0;
		padding-block-start: var(--studio-gap-2);
	}

	dt {
		color: var(--studio-text-muted);
	}

	dd {
		margin: 0;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
