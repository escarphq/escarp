<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveRevisionPath } from '#lib/features/articles/address.ts';
	import { formatRevisionDate } from '#lib/features/articles/format.ts';
	import { numberCitedSources } from '#lib/features/documents/citations.ts';
	import type { ResolvedLayout } from '#lib/features/documents/layout.ts';
	import { listReadingOrder } from '#lib/features/documents/tree.ts';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import type { LayoutMode } from '../canvas/canvas-editor.svelte.ts';
	import { findCanvas } from '../core/document-height.ts';
	import { countDiagnostics, summarizeDiagnostics } from '../checks/diagnostics.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import { listLanguageOptions } from '../drafts/languages.ts';
	import ProfileSection from '../profile/ProfileSection.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import TextField from '../ui/TextField.svelte';
	import BreakpointList from './BreakpointList.svelte';
	import type { BreakpointItem } from './breakpoints.ts';
	import { LAYOUT_MODE_LABELS } from './layout-notes.ts';
	import { INSPECTED_BREAKPOINTS, readLayoutMode } from './placements.ts';
	import PublishedAddressFields from './PublishedAddressFields.svelte';

	const session = getStudioSession();
	const { editor, profile, publishedAddress } = session;

	const MISSING_TITLE_REASON = 'This document has no title heading.';
	const FORMATTED_TITLE_REASON = 'The title contains formatting. Edit it with the text editor.';

	const document = $derived(session.document);
	const title = $derived(session.title);
	const translationSource = $derived(
		session.sync.target.kind === 'new' ? session.sync.target.translationSource : undefined
	);
	const titleReason = $derived.by(() => {
		if (session.titleHeadingId === undefined) return MISSING_TITLE_REASON;
		return title.editable ? undefined : FORMATTED_TITLE_REASON;
	});
	const revision = $derived(session.article?.revision);
	const nodeCount = $derived(Object.keys(document.nodes).length);
	const sourceCount = $derived(Object.keys(document.sources).length);
	const citedCount = $derived(
		numberCitedSources(document, listReadingOrder(document, editor.tree)).size
	);
	const checkSummary = $derived(summarizeDiagnostics(countDiagnostics(session.check(document))));

	function describeSources(total: number, cited: number): string {
		if (total === 0) return 'None';
		return `${total}, ${cited} cited`;
	}

	function describeCanvas(
		mode: LayoutMode,
		layout: ResolvedLayout | undefined,
		height: number | undefined
	): string {
		if (!layout) return LAYOUT_MODE_LABELS.flow;
		if (mode === 'inherited') return `Scaled from ${BREAKPOINT_LABELS[layout.source]}`;
		return `${layout.width} × ${height ?? layout.height}`;
	}

	const canvasItems: BreakpointItem[] = $derived(
		INSPECTED_BREAKPOINTS.map((breakpoint) => {
			const mode = readLayoutMode(editor.articleLayouts, breakpoint);
			const layout = editor.articleLayouts[breakpoint];
			return {
				breakpoint,
				detail: describeCanvas(
					mode,
					layout,
					findCanvas(document, document.root, breakpoint)?.height
				),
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
	{#if publishedAddress}
		<PublishedAddressFields address={publishedAddress} />
	{:else if session.language !== undefined}
		<FieldRow label="Language">
			<SelectField
				label="Language"
				hiddenLabel
				options={listLanguageOptions(session.language)}
				value={session.language}
				onchange={(language: string) => session.sync.setLanguage(language)}
			/>
		</FieldRow>
	{/if}
	{#if translationSource}
		<FieldRow label="Translated from">
			<a
				class="original"
				href={resolveRevisionPath(
					{ slug: translationSource.articleId },
					translationSource.revisionId
				)}
				target="_blank"
			>
				Original version
			</a>
		</FieldRow>
	{/if}
	<PropertyList
		properties={[
			{ label: 'Kind', value: profile ? 'Profile page' : 'Article' },
			...(profile
				? []
				: revision
					? [
							{ label: 'Revision', value: formatRevisionDate(revision.createdAt) },
							{ label: 'Author', value: revision.author?.username ?? 'Unknown' }
						]
					: [{ label: 'Revision', value: 'Not published' }]),
			{ label: 'Schema', value: `Version ${document.schema}` },
			{ label: 'Elements', value: String(nodeCount) },
			{ label: 'Sources', value: describeSources(sourceCount, citedCount) },
			{ label: 'Checks', value: checkSummary }
		]}
	/>
	{#if titleReason}
		<p class="note">{titleReason}</p>
	{/if}
</PanelSection>

{#if profile}
	<ProfileSection page={profile} />
{/if}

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
	.original {
		color: var(--studio-accent-text);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
