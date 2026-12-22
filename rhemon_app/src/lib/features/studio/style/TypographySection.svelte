<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ALargeSmall from '@lucide/svelte/icons/a-large-small';
	import AlignVerticalSpaceAround from '@lucide/svelte/icons/align-vertical-space-around';
	import BetweenHorizontalStart from '@lucide/svelte/icons/between-horizontal-start';
	import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
	import TextAlignCenter from '@lucide/svelte/icons/text-align-center';
	import TextAlignEnd from '@lucide/svelte/icons/text-align-end';
	import TextAlignJustify from '@lucide/svelte/icons/text-align-justify';
	import TextAlignStart from '@lucide/svelte/icons/text-align-start';
	import { deriveHeadingLevels } from '#lib/features/documents/headings.ts';
	import { STYLE_LIMITS } from '#lib/features/documents/node-style.ts';
	import type { FontFamily, NodeId, TextAlign, Typography } from '#lib/features/documents/types.ts';
	import PaintFields from '../inspector/PaintFields.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import { findDefaultTypography } from './default-typography.ts';
	import FontPicker from './FontPicker.svelte';
	import { describeWeight, listWeights } from './fonts.ts';
	import { CLEARED_TYPOGRAPHY, patchTypography, readStyle, shareValue } from './style-edit.ts';
	import StyleProperty from './StyleProperty.svelte';
	import StyleSection from './StyleSection.svelte';
	import { createStyleWriter } from './style-writer.ts';
	import { DEFAULT_INK } from './default-colors.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	type NumberProperty = 'size' | 'lineHeight' | 'letterSpacing' | 'paragraphSpacing';

	const PERCENT = 100;
	const LINE_HEIGHT_STEP = 0.05;
	const LINE_HEIGHT_LARGE_STEP = 0.2;
	const PARAGRAPH_SPACING = 16;
	const INITIAL_TEXT_COLOR = DEFAULT_INK;
	const DEFAULT_WEIGHT = 'default';
	const MIXED_WEIGHT = 'mixed';
	const ALIGNMENTS = [
		{ value: 'start', label: m.studio_typography_align_start(), icon: TextAlignStart },
		{ value: 'center', label: m.studio_typography_align_center(), icon: TextAlignCenter },
		{ value: 'end', label: m.studio_typography_align_end(), icon: TextAlignEnd },
		{ value: 'justify', label: m.studio_typography_align_justify(), icon: TextAlignJustify }
	] as const;

	let { ids }: Props = $props();

	const { editor } = getStudioSession();
	const writer = createStyleWriter(editor, () => ids);

	const nodes = $derived(ids.map((id) => editor.document.nodes[id]));
	const typographies = $derived(nodes.map((node) => readStyle(node).typography));
	const headingLevels = $derived(deriveHeadingLevels(editor.document, editor.tree));
	const defaults = $derived(
		nodes.map((node, index) => findDefaultTypography(node, headingLevels.get(ids[index])))
	);
	const font = $derived(shareValue(typographies.map((typography) => typography?.font)));
	const defaultFont = $derived(shareValue(defaults.map((typography) => typography.font)).value);
	const effectiveFont = $derived(font.mixed ? undefined : (font.value ?? defaultFont));
	const defaultSize = $derived(shareValue(defaults.map(({ size }) => size)).value);
	const defaultWeight = $derived(shareValue(defaults.map(({ weight }) => weight)).value);
	const defaultLineHeight = $derived(
		shareValue(defaults.map(({ lineHeight }) => lineHeight)).value
	);
	const size = $derived(share('size'));
	const weight = $derived(shareValue(typographies.map((typography) => typography?.weight)));
	const lineHeight = $derived(share('lineHeight'));
	const letterSpacing = $derived(share('letterSpacing'));
	const paragraphSpacing = $derived(share('paragraphSpacing'));
	const align = $derived(shareValue(typographies.map((typography) => typography?.align)));
	const colors = $derived(
		new Map(ids.map((id, index) => [id, typographies[index]?.color] as const))
	);
	const hasParagraphs = $derived(nodes.every((node) => node.type === 'text'));
	const weightOptions = $derived([
		...(weight.mixed ? [{ value: MIXED_WEIGHT, label: m.studio_color_mixed() }] : []),
		{
			value: DEFAULT_WEIGHT,
			label:
				defaultWeight === undefined
					? m.studio_typography_default()
					: m.studio_typography_default_weight({ weight: describeWeight(defaultWeight) })
		},
		...listWeights(effectiveFont, weight.value).map((value) => ({
			value: String(value),
			label: describeWeight(value)
		}))
	]);
	const weightValue = $derived(
		weight.mixed ? MIXED_WEIGHT : String(weight.value ?? DEFAULT_WEIGHT)
	);

	function share(property: NumberProperty) {
		return shareValue(typographies.map((typography) => typography?.[property]));
	}

	function patch(fields: Partial<Typography>) {
		return (current: Typography | undefined) => patchTypography(current, fields);
	}

	function commit(property: string, fields: Partial<Typography>) {
		writer.commit('typography', patch(fields), property);
	}

	function preview(fields: Partial<Typography>) {
		writer.preview('typography', patch(fields));
	}

	function changeWeight(value: string) {
		if (value === MIXED_WEIGHT) return;
		commit('weight', { weight: value === DEFAULT_WEIGHT ? undefined : Number(value) });
	}

	function applyColors(paints: ReadonlyMap<NodeId, string>) {
		return (current: Typography | undefined, id: NodeId) =>
			patchTypography(current, { color: paints.get(id) });
	}
</script>

<StyleSection
	title={m.studio_style_typography()}
	modified={typographies.some((typography) => typography !== undefined)}
	onreset={() => writer.commit('typography', patch(CLEARED_TYPOGRAPHY))}
>
	<FontPicker
		value={effectiveFont}
		onchange={(value: FontFamily) => commit('font', { font: value })}
	/>
	<FieldRow label={m.studio_typography_size()}>
		<NumberField
			label={m.studio_typography_size()}
			icon={ALargeSmall}
			value={size.value}
			base={defaultSize}
			mixed={size.mixed}
			placeholder={defaultSize?.toString()}
			unit="px"
			precision={1}
			{...STYLE_LIMITS.fontSize}
			onpreview={(value: number) => preview({ size: value })}
			oncancel={() => writer.cancel()}
			oncommit={(value: number) => commit('size', { size: value })}
		/>
	</FieldRow>
	<FieldRow label={m.studio_typography_weight()}>
		<SelectField
			label={m.studio_typography_weight()}
			hiddenLabel
			options={weightOptions}
			value={weightValue}
			onchange={changeWeight}
		/>
	</FieldRow>
	<FieldRow label={m.studio_typography_line_height()}>
		<NumberField
			label={m.studio_typography_line_height()}
			icon={AlignVerticalSpaceAround}
			value={lineHeight.value}
			base={defaultLineHeight}
			mixed={lineHeight.mixed}
			placeholder={defaultLineHeight?.toString()}
			step={LINE_HEIGHT_STEP}
			largeStep={LINE_HEIGHT_LARGE_STEP}
			precision={2}
			{...STYLE_LIMITS.lineHeight}
			onpreview={(value: number) => preview({ lineHeight: value })}
			oncancel={() => writer.cancel()}
			oncommit={(value: number) => commit('line-height', { lineHeight: value })}
		/>
	</FieldRow>
	<FieldRow label={m.studio_typography_letter_spacing()}>
		<NumberField
			label={m.studio_typography_letter_spacing()}
			icon={MoveHorizontal}
			value={letterSpacing.value === undefined ? undefined : letterSpacing.value * PERCENT}
			base={0}
			mixed={letterSpacing.mixed}
			placeholder="0"
			unit="%"
			precision={1}
			min={STYLE_LIMITS.letterSpacing.min * PERCENT}
			max={STYLE_LIMITS.letterSpacing.max * PERCENT}
			onpreview={(value: number) => preview({ letterSpacing: value / PERCENT })}
			oncancel={() => writer.cancel()}
			oncommit={(value: number) => commit('letter-spacing', { letterSpacing: value / PERCENT })}
		/>
	</FieldRow>
	{#if hasParagraphs}
		<FieldRow label={m.studio_typography_paragraphs()}>
			<NumberField
				label={m.studio_typography_paragraph_spacing()}
				icon={BetweenHorizontalStart}
				value={paragraphSpacing.value}
				base={PARAGRAPH_SPACING}
				mixed={paragraphSpacing.mixed}
				placeholder={PARAGRAPH_SPACING.toString()}
				unit="px"
				{...STYLE_LIMITS.paragraphSpacing}
				onpreview={(value: number) => preview({ paragraphSpacing: value })}
				oncancel={() => writer.cancel()}
				oncommit={(value: number) => commit('paragraph-spacing', { paragraphSpacing: value })}
			/>
		</FieldRow>
	{/if}
	<Segmented
		label={m.studio_typography_alignment()}
		options={ALIGNMENTS}
		value={align.mixed ? undefined : (align.value ?? 'start')}
		iconOnly
		onchange={(value: TextAlign) => commit('align', { align: value })}
	/>
	<StyleProperty
		title={m.studio_typography_color()}
		present={typographies.some((typography) => typography?.color !== undefined)}
		onadd={() => commit('color', { color: INITIAL_TEXT_COLOR })}
		onremove={() => commit('color', { color: undefined })}
	>
		<PaintFields
			label={m.studio_typography_color()}
			paints={colors}
			initial={INITIAL_TEXT_COLOR}
			onpreview={(paints: Map<NodeId, string>) => writer.preview('typography', applyColors(paints))}
			oncancel={() => writer.cancel()}
			oncommit={(paints: Map<NodeId, string>) =>
				writer.commit('typography', applyColors(paints), 'color')}
		/>
	</StyleProperty>
</StyleSection>
