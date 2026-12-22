<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
	import DocumentColors from '../palette/DocumentColors.svelte';
	import StylePresetList from '../style-presets/StylePresetList.svelte';
	import ColumnGridSection from './ColumnGridSection.svelte';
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
	import PublishedTextKindField from './PublishedTextKindField.svelte';

	const session = getStudioSession();
	const { editor, profile, publishedAddress, publishedTextKind } = session;

	const MISSING_TITLE_REASON = m.studio_document_no_title_reason();
	const FORMATTED_TITLE_REASON = m.studio_document_title_formatted_reason();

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
		if (total === 0) return m.studio_document_none();
		return m.studio_document_sources_count({ total, cited });
	}

	function describeCanvas(
		mode: LayoutMode,
		layout: ResolvedLayout | undefined,
		height: number | undefined
	): string {
		if (!layout) return LAYOUT_MODE_LABELS.flow;
		if (mode === 'inherited')
			return m.studio_document_scaled_from({ label: BREAKPOINT_LABELS[layout.source] });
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

<PanelSection title={m.studio_inspector_tab_document()}>
	<FieldRow label={m.studio_field_title()}>
		<TextField
			label={m.studio_field_title()}
			value={title.text}
			disabled={titleReason !== undefined}
			reason={titleReason}
			oncommit={(text: string) => session.renameTitle(text)}
		/>
	</FieldRow>
	{#if publishedAddress}
		<PublishedAddressFields address={publishedAddress} />
	{:else if session.language !== undefined}
		<FieldRow label={m.studio_publish_field_language()}>
			<SelectField
				label={m.studio_publish_field_language()}
				hiddenLabel
				options={listLanguageOptions(session.language)}
				value={session.language}
				onchange={(language: string) => session.sync.setLanguage(language)}
			/>
		</FieldRow>
	{/if}
	{#if publishedTextKind}
		<PublishedTextKindField published={publishedTextKind} />
	{/if}
	{#if translationSource}
		<FieldRow label={m.studio_document_translated_from()}>
			<a
				class="original"
				href={resolveRevisionPath(
					{ slug: translationSource.articleId },
					translationSource.revisionId
				)}
				target="_blank"
			>
				{m.studio_document_original_version()}
			</a>
		</FieldRow>
	{/if}
	<PropertyList
		properties={[
			{
				label: m.studio_field_kind(),
				value: profile ? m.studio_document_kind_profile() : m.studio_element_article()
			},
			...(profile
				? []
				: revision
					? [
							{ label: m.studio_field_revision(), value: formatRevisionDate(revision.createdAt) },
							{
								label: m.studio_field_author(),
								value: revision.author?.username ?? m.studio_document_unknown()
							}
						]
					: [{ label: m.studio_field_revision(), value: m.studio_document_not_published() }]),
			{
				label: m.studio_field_schema(),
				value: m.studio_document_schema_version({ version: document.schema })
			},
			{ label: m.studio_field_elements(), value: String(nodeCount) },
			{ label: m.studio_field_sources(), value: describeSources(sourceCount, citedCount) },
			{ label: m.studio_field_checks(), value: checkSummary }
		]}
	/>
	{#if titleReason}
		<p class="note">{titleReason}</p>
	{/if}
</PanelSection>

{#if profile}
	<ProfileSection page={profile} />
{/if}

<PanelSection title={m.studio_inspector_canvas()} note={m.studio_document_canvas_note()}>
	<BreakpointList
		label={m.studio_document_canvas_sizes()}
		items={canvasItems}
		active={editor.breakpoint}
		onselect={(breakpoint: Breakpoint) => session.setBreakpoint(breakpoint)}
	/>
</PanelSection>

<ColumnGridSection id={editor.document.root} />

<DocumentColors />

<StylePresetList />

<PanelSection title={m.studio_reading_order()}>
	<p class="note">
		{m.studio_document_reading_order_note()}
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
