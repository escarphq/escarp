<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { STYLE_LIMITS, type BorderLine } from '#lib/features/documents/node-style.ts';
	import type { Border, NodeId } from '#lib/features/documents/types.ts';
	import PaintFields from '../inspector/PaintFields.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import { patchBorder, readStyle, shareValue } from './style-edit.ts';
	import StyleToggle from './StyleToggle.svelte';
	import { createStyleWriter } from './style-writer.ts';
	import { DEFAULT_INK } from './default-colors.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	const DEFAULT_BORDER: Border = { color: DEFAULT_INK, width: 2 };
	const MIN_WIDTH = 0.5;
	const LINES: readonly { value: BorderLine; label: string }[] = [
		{ value: 'solid', label: m.studio_border_solid() },
		{ value: 'dashed', label: m.studio_border_dashed() },
		{ value: 'dotted', label: m.studio_border_dotted() }
	];

	let { ids }: Props = $props();

	const { editor } = getStudioSession();
	const writer = createStyleWriter(editor, () => ids);

	const borders = $derived(ids.map((id) => readStyle(editor.document.nodes[id]).border));
	const present = $derived(borders.some((border) => border !== undefined));
	const colors = $derived(new Map(ids.map((id, index) => [id, borders[index]?.color] as const)));
	const width = $derived(shareValue(borders.map((border) => border?.width)));
	const line = $derived(shareValue(borders.map((border) => border?.line)));

	function patch(fields: Partial<Border>) {
		return (current: Border | undefined) => patchBorder(current ?? DEFAULT_BORDER, fields);
	}

	function applyColors(paints: ReadonlyMap<NodeId, string>) {
		return (current: Border | undefined, id: NodeId) =>
			patchBorder(current ?? DEFAULT_BORDER, { color: paints.get(id) ?? DEFAULT_BORDER.color });
	}

	function changeLine(value: BorderLine) {
		writer.commit('border', patch({ line: value === 'solid' ? undefined : value }));
	}
</script>

<PanelSection title={m.studio_style_border()}>
	{#snippet actions()}
		<StyleToggle
			title={m.studio_style_border()}
			{present}
			onadd={() => writer.commit('border', () => DEFAULT_BORDER)}
			onremove={() => writer.commit('border', () => undefined)}
		/>
	{/snippet}
	{#if present}
		<PaintFields
			label={m.studio_style_border()}
			paints={colors}
			initial={DEFAULT_BORDER.color}
			onpreview={(paints: Map<NodeId, string>) => writer.preview('border', applyColors(paints))}
			oncancel={() => writer.cancel()}
			oncommit={(paints: Map<NodeId, string>) =>
				writer.commit('border', applyColors(paints), 'color')}
		/>
		<FieldRow label={m.studio_border_width()}>
			<NumberField
				label={m.studio_border_width()}
				prefix="W"
				value={width.value}
				base={DEFAULT_BORDER.width}
				mixed={width.mixed}
				unit="px"
				precision={1}
				min={MIN_WIDTH}
				max={STYLE_LIMITS.borderWidth.max}
				onpreview={(value: number) => writer.preview('border', patch({ width: value }))}
				oncancel={() => writer.cancel()}
				oncommit={(value: number) => writer.commit('border', patch({ width: value }), 'width')}
			/>
		</FieldRow>
		<Segmented
			label={m.studio_border_line()}
			options={LINES}
			value={line.mixed ? undefined : (line.value ?? 'solid')}
			onchange={changeLine}
		/>
	{/if}
</PanelSection>
