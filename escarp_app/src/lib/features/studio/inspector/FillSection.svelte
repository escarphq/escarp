<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Blend from '@lucide/svelte/icons/blend';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import ColorField from './ColorField.svelte';
	import { joinFill, splitFill, type FillParts, type HexInput } from './fill.ts';
	import { commitShapeFills, previewShapeFills } from './inspector-actions.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const FULL_OPACITY = 100;
	const FALLBACK_COLOR = '#000000';

	const fills = $derived(
		new Map(ids.map((id) => [id, splitFill(editor.document.nodes[id]?.fill)] as const))
	);
	const parts = $derived([...fills.values()]);
	const color = $derived(shared((fill) => fill?.color));
	const opacity = $derived(shared((fill) => fill?.opacity));
	const fill = $derived(color === undefined ? undefined : joinFill(color, opacity ?? FULL_OPACITY));
	const reason = $derived(editor.editable ? undefined : session.freeLayoutReason());

	function shared<Value>(read: (fill: FillParts | undefined) => Value): Value | undefined {
		const values = parts.map(read);
		return values.every((value) => value === values[0]) ? values[0] : undefined;
	}

	function buildFills(change: (current: FillParts | undefined) => FillParts): Map<NodeId, string> {
		return new Map(
			[...fills].map(([id, current]) => {
				const next = change(current);
				return [id, joinFill(next.color, next.opacity)];
			})
		);
	}

	function withColor(input: HexInput) {
		return buildFills((current) => ({
			color: input.color,
			opacity: input.opacity ?? current?.opacity ?? FULL_OPACITY
		}));
	}

	function withOpacity(value: number) {
		return buildFills((current) => ({
			color: current?.color ?? color ?? FALLBACK_COLOR,
			opacity: value
		}));
	}
</script>

<PanelSection title="Fill">
	<div class="row">
		<ColorField
			label="Fill"
			{color}
			{fill}
			disabled={reason !== undefined}
			{reason}
			onpreview={(value: string) => previewShapeFills(editor, withColor({ color: value }))}
			oncancel={() => editor.store.cancelPreview()}
			oncommit={(input: HexInput) => commitShapeFills(editor, withColor(input))}
		/>
		<NumberField
			label="Opacity"
			icon={Blend}
			value={opacity}
			mixed={opacity === undefined}
			unit="%"
			min={0}
			max={FULL_OPACITY}
			disabled={reason !== undefined}
			{reason}
			oncommit={(value: number) => commitShapeFills(editor, withOpacity(value))}
		/>
	</div>
</PanelSection>

<style>
	.row {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr)) var(--studio-field-height);
		align-items: start;
		gap: var(--studio-gap-3);
	}
</style>
