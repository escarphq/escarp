<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import AlignCenterVertical from '@lucide/svelte/icons/align-center-vertical';
	import AlignEndVertical from '@lucide/svelte/icons/align-end-vertical';
	import AlignStartVertical from '@lucide/svelte/icons/align-start-vertical';
	import ArrowDown from '@lucide/svelte/icons/arrow-down';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Move from '@lucide/svelte/icons/move';
	import StretchVertical from '@lucide/svelte/icons/stretch-vertical';
	import TextAlignStart from '@lucide/svelte/icons/text-align-start';
	import { AUTO_LAYOUT_SPACING_MAX } from '#lib/features/documents/layout.ts';
	import type { AutoAlign, GroupNode, NodeId } from '#lib/features/documents/types.ts';
	import {
		changeAutoLayout,
		changeGroupLayoutMode,
		describeGroupLayoutBlocker
	} from '../canvas/actions.ts';
	import {
		describeLayoutModeBlocker,
		readGroupLayout,
		type GroupLayoutMode
	} from '../canvas/grouping.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const UNKNOWN_REASON = m.studio_group_unknown_reason();
	const PREVIEW_REASON = m.studio_group_preview_reason();

	const MODES = [
		{ value: 'free', label: m.studio_group_mode_free(), icon: Move },
		{ value: 'row', label: m.studio_group_mode_row(), icon: ArrowRight },
		{ value: 'column', label: m.studio_group_mode_column(), icon: ArrowDown },
		{ value: 'flow', label: m.studio_group_mode_flow(), icon: TextAlignStart }
	] as const;

	const ALIGNMENTS = [
		{ value: 'start', label: m.studio_group_align_start(), icon: AlignStartVertical },
		{ value: 'center', label: m.studio_group_align_center(), icon: AlignCenterVertical },
		{ value: 'end', label: m.studio_group_align_end(), icon: AlignEndVertical },
		{ value: 'stretch', label: m.studio_group_align_stretch(), icon: StretchVertical }
	] as const;

	const group = $derived(editor.document.nodes[id] as GroupNode | undefined);
	const state = $derived(readGroupLayout(group, editor.breakpoint));
	const reason = $derived(
		editor.readerPreview
			? PREVIEW_REASON
			: (describeGroupLayoutBlocker(editor, id) ??
					(state.mode === 'unknown' ? UNKNOWN_REASON : undefined))
	);
	const modeOptions = $derived(
		MODES.map((option) => {
			const blocker = describeLayoutModeBlocker(group, editor.breakpoint, option.value);
			return { ...option, disabled: blocker !== undefined, reason: blocker };
		})
	);
	const note = $derived(describeNote());

	function describeNote(): string {
		const label = BREAKPOINT_LABELS[editor.breakpoint];
		if (state.inheritedFrom) {
			return m.studio_group_note_inherited({
				label,
				source: BREAKPOINT_LABELS[state.inheritedFrom]
			});
		}
		if (state.mode === 'flow') return m.studio_group_note_flow({ label });
		if (state.mode === 'free') return m.studio_group_note_free();
		if (state.mode === 'unknown') return UNKNOWN_REASON;
		return m.studio_group_note_auto();
	}
</script>

<PanelSection title={m.studio_artboard_layout()}>
	<Segmented
		label={m.studio_group_layout()}
		options={modeOptions}
		value={state.mode === 'unknown' ? undefined : state.mode}
		disabled={reason !== undefined}
		{reason}
		onchange={(mode: GroupLayoutMode) => changeGroupLayoutMode(editor, id, mode)}
	/>
	{#if state.auto}
		<div class="pair">
			<NumberField
				label={m.studio_group_gap()}
				prefix={m.studio_group_gap()}
				value={state.auto.gap}
				unit="px"
				min={0}
				max={AUTO_LAYOUT_SPACING_MAX}
				disabled={reason !== undefined}
				{reason}
				oncommit={(gap: number) => changeAutoLayout(editor, id, { gap })}
			/>
			<NumberField
				label={m.studio_group_padding()}
				prefix={m.studio_group_pad_prefix()}
				value={state.auto.padding}
				unit="px"
				min={0}
				max={AUTO_LAYOUT_SPACING_MAX}
				disabled={reason !== undefined}
				{reason}
				oncommit={(padding: number) => changeAutoLayout(editor, id, { padding })}
			/>
		</div>
		<Segmented
			label={m.studio_group_alignment()}
			options={ALIGNMENTS}
			value={state.auto.align}
			iconOnly
			disabled={reason !== undefined}
			{reason}
			onchange={(align: AutoAlign) => changeAutoLayout(editor, id, { align })}
		/>
	{/if}
	<p class="note">{note}</p>
</PanelSection>

<style>
	.pair {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		gap: var(--studio-gap-3);
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
