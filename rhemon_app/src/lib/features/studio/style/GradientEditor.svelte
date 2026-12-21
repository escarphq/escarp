<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ArrowRightLeft from '@lucide/svelte/icons/arrow-right-left';
	import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
	import Plus from '@lucide/svelte/icons/plus';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { MAX_GRADIENT_STOPS } from '#lib/features/documents/limits.ts';
	import { resolveGradient, STYLE_LIMITS } from '#lib/features/documents/node-style.ts';
	import type { Gradient } from '#lib/features/documents/types.ts';
	import { formatGradient } from '#lib/features/reader/box-style.ts';
	import type { Point } from '../canvas/geometry.ts';
	import PaintFields from '../inspector/PaintFields.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import IconButton from '../ui/IconButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import AngleDial from './AngleDial.svelte';
	import GradientBar from './GradientBar.svelte';
	import {
		addStop,
		canAddStop,
		canRemoveStop,
		changeGradientType,
		colorStop,
		findWidestGap,
		moveStop,
		removeStop,
		reverseStops,
		type GradientType,
		type StopEdit
	} from './gradient-edit.ts';
	import PointFields from './PointFields.svelte';
	import PointPad from './PointPad.svelte';

	interface Props {
		gradient: Gradient;
		onpreview: (gradient: Gradient) => void;
		oncancel: () => void;
		oncommit: (gradient: Gradient, field?: string) => void;
	}

	const PERCENT = 100;
	const ANGLE_LARGE_STEP = 15;
	const MIN_RADIUS = 0.01;
	const STOP_KEY = 'stop';
	const TYPES: readonly { value: GradientType; label: string }[] = [
		{ value: 'linear', label: m.studio_gradient_linear() },
		{ value: 'radial', label: m.studio_gradient_radial() }
	];

	let { gradient, onpreview, oncancel, oncommit }: Props = $props();

	let selected = $state(0);

	const index = $derived(Math.min(selected, gradient.stops.length - 1));
	const stop = $derived(gradient.stops[index]);
	const resolved = $derived(resolveGradient(gradient));

	function applyStop(edit: StopEdit | undefined, field?: string) {
		if (!edit) return;
		selected = edit.index;
		oncommit(edit.gradient, field);
	}

	function previewStop(edit: StopEdit) {
		selected = edit.index;
		onpreview(edit.gradient);
	}

	function reverse() {
		applyStop({ gradient: reverseStops(gradient), index: gradient.stops.length - 1 - index });
	}

	function withStopColor(paints: ReadonlyMap<string, string>): Gradient {
		return colorStop(gradient, index, paints.get(STOP_KEY) ?? stop.color);
	}
</script>

<div class="type">
	<Segmented
		label={m.studio_gradient_type()}
		options={TYPES}
		value={gradient.type}
		onchange={(type: GradientType) => oncommit(changeGradientType(gradient, type))}
	/>
	<IconButton
		icon={ArrowRightLeft}
		label={m.studio_gradient_reverse()}
		size="sm"
		onclick={reverse}
	/>
</div>
<GradientBar
	{gradient}
	selected={index}
	onselect={(next: number) => (selected = next)}
	{onpreview}
	{oncancel}
	oncommit={(next: Gradient) => oncommit(next, 'stop-position')}
/>
<PaintFields
	label={m.studio_gradient_stop({ index: index + 1 })}
	paints={new Map([[STOP_KEY, stop.color]])}
	onpreview={(paints: Map<string, string>) => onpreview(withStopColor(paints))}
	{oncancel}
	oncommit={(paints: Map<string, string>) => oncommit(withStopColor(paints), `stop-color-${index}`)}
/>
<div class="position">
	<FieldRow label={m.studio_gradient_position()}>
		<NumberField
			label={m.studio_gradient_position()}
			icon={MoveHorizontal}
			value={stop.position * PERCENT}
			unit="%"
			precision={1}
			min={0}
			max={PERCENT}
			onpreview={(value: number) => previewStop(moveStop(gradient, index, value / PERCENT))}
			{oncancel}
			oncommit={(value: number) =>
				applyStop(moveStop(gradient, index, value / PERCENT), 'stop-position')}
		/>
	</FieldRow>
	<IconButton
		icon={Trash2}
		label={m.studio_gradient_remove_stop()}
		size="sm"
		disabled={!canRemoveStop(gradient)}
		reason={m.studio_gradient_remove_stop_reason()}
		onclick={() => applyStop(removeStop(gradient, index))}
	/>
	<IconButton
		icon={Plus}
		label={m.studio_gradient_add_stop()}
		size="sm"
		disabled={!canAddStop(gradient)}
		reason={m.studio_gradient_add_stop_reason({ count: MAX_GRADIENT_STOPS })}
		onclick={() => applyStop(addStop(gradient, findWidestGap(gradient)))}
	/>
</div>
{#if gradient.type === 'linear'}
	<div class="angle">
		<FieldRow label={m.studio_gradient_angle()}>
			<NumberField
				label={m.studio_gradient_angle()}
				icon={RotateCw}
				value={gradient.angle}
				unit="°"
				largeStep={ANGLE_LARGE_STEP}
				{...STYLE_LIMITS.gradientAngle}
				onpreview={(angle: number) => onpreview({ ...gradient, angle })}
				{oncancel}
				oncommit={(angle: number) => oncommit({ ...gradient, angle }, 'angle')}
			/>
		</FieldRow>
		<AngleDial
			angle={gradient.angle}
			onpreview={(angle: number) => onpreview({ ...gradient, angle })}
			{oncancel}
			oncommit={(angle: number) => oncommit({ ...gradient, angle })}
		/>
	</div>
{:else}
	<PointPad
		x={gradient.x}
		y={gradient.y}
		onpreview={(point: Point) => onpreview({ ...gradient, ...point })}
		{oncancel}
		oncommit={(point: Point) => oncommit({ ...gradient, ...point })}
	>
		<span class="sample">
			<span style:background-image={resolved && formatGradient(resolved)}></span>
		</span>
	</PointPad>
	<PointFields
		label={m.studio_gradient_center()}
		x={gradient.x}
		y={gradient.y}
		onpreview={(point: Point) => onpreview({ ...gradient, ...point })}
		{oncancel}
		oncommit={(point: Point) => oncommit({ ...gradient, ...point }, 'center')}
	/>
	<FieldRow label={m.studio_gradient_radius()}>
		<NumberField
			label={m.studio_gradient_radius()}
			prefix="R"
			value={gradient.radius * PERCENT}
			unit="%"
			min={MIN_RADIUS * PERCENT}
			max={STYLE_LIMITS.gradientRadius.max * PERCENT}
			onpreview={(value: number) => onpreview({ ...gradient, radius: value / PERCENT })}
			{oncancel}
			oncommit={(value: number) => oncommit({ ...gradient, radius: value / PERCENT }, 'radius')}
		/>
	</FieldRow>
{/if}

<style>
	.type,
	.angle {
		display: grid;
		grid-template-columns: minmax(0, 1fr) var(--studio-field-height);
		align-items: center;
		gap: var(--studio-gap-3);
	}

	.position {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto auto;
		align-items: center;
		gap: var(--studio-gap-1);
	}

	.sample {
		position: absolute;
		inset: 0;
		overflow: hidden;
		border-radius: inherit;
		container-type: size;
	}

	.sample span {
		position: absolute;
		inset: 0;
	}
</style>
