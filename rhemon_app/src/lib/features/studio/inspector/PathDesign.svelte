<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Minus from '@lucide/svelte/icons/minus';
	import Spline from '@lucide/svelte/icons/spline';
	import type { NodeId, Stroke } from '#lib/features/documents/types.ts';
	import type { PointKind } from '../drawing/drawing.svelte.ts';
	import {
		changePathFills,
		changePathStrokes,
		findPathNode,
		setPathsClosed
	} from '../drawing/path-actions.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import Toggle from '../ui/Toggle.svelte';
	import PaintSection from './PaintSection.svelte';
	import StrokeSection from './StrokeSection.svelte';
	import { DEFAULT_ACCENT_FILL } from '../style/default-colors.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const session = getStudioSession();
	const { editor, drawing } = session;

	const INITIAL_FILL = DEFAULT_ACCENT_FILL;
	const POINT_KINDS: readonly { value: PointKind; label: string }[] = [
		{ value: 'corner', label: m.studio_path_point_corner() },
		{ value: 'smooth', label: m.studio_path_point_smooth() }
	];

	const nodes = $derived(ids.map((id) => [id, findPathNode(editor, id)] as const));
	const strokes = $derived(new Map(nodes.map(([id, node]) => [id, node?.stroke])));
	const fills = $derived(new Map(nodes.map(([id, node]) => [id, node?.fill])));
	const closed = $derived(nodes.every(([, node]) => node?.closed === true));
	const editing = $derived(drawing.editPath !== undefined);
	const editReason = $derived.by(() => {
		if (ids.length !== 1) return m.studio_path_select_single();
		return drawing.canEdit(ids[0]) ? undefined : session.freeLayoutReason();
	});

	function commitStrokes(next: Map<NodeId, Stroke | undefined>, field: 'color' | 'width') {
		const coalesceKey = field === 'width' ? `stroke-width-${ids.join(',')}` : undefined;
		editor.store.commit(changePathStrokes(editor, next), { coalesceKey });
	}
</script>

<PanelSection title={m.studio_path_title()}>
	<div class="row">
		<span class="label">{m.studio_path_edit_points()}</span>
		<Toggle
			label={m.studio_path_edit_points()}
			checked={editing}
			disabled={editReason !== undefined}
			reason={editReason}
			onchange={(checked: boolean) => (checked ? drawing.startEdit(ids[0]) : drawing.finishEdit())}
		/>
	</div>
	{#if editing}
		<div class="point">
			<Segmented
				label={m.studio_path_point_type()}
				options={POINT_KINDS}
				value={drawing.pointKind}
				disabled={drawing.pointIndex === undefined}
				reason={m.studio_path_select_point()}
				onchange={(kind: PointKind) => drawing.setPointKind(kind)}
			/>
			<IconButton
				icon={Minus}
				label={m.studio_history_remove_point()}
				size="sm"
				disabled={drawing.pointIndex === undefined}
				reason={m.studio_path_select_point()}
				onclick={() => drawing.removePoint()}
			/>
		</div>
	{/if}
	<div class="row">
		<span class="label">
			<Spline class="studio-icon" aria-hidden="true" />
			{m.studio_path_closed()}
		</span>
		<Toggle
			label={m.studio_path_closed()}
			checked={closed}
			onchange={(checked: boolean) => setPathsClosed(editor, ids, checked)}
		/>
	</div>
</PanelSection>

<StrokeSection
	{strokes}
	onpreview={(next: Map<NodeId, Stroke | undefined>) =>
		editor.store.preview(changePathStrokes(editor, next))}
	oncancel={() => editor.store.cancelPreview()}
	oncommit={commitStrokes}
/>
<PaintSection
	title={m.studio_inspector_fill()}
	paints={fills}
	removable
	initial={INITIAL_FILL}
	disabled={!closed}
	reason={m.studio_path_fill_reason()}
	onpreview={(next: Map<NodeId, string>) => editor.store.preview(changePathFills(editor, next))}
	oncancel={() => editor.store.cancelPreview()}
	oncommit={(next: Map<NodeId, string | undefined>) =>
		editor.store.commit(changePathFills(editor, next))}
/>

<style>
	.row,
	.point {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		min-block-size: var(--studio-field-height);
	}

	.label {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		color: var(--studio-text-muted);
	}
</style>
