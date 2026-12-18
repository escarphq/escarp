<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { StudioTheme } from '../../session/studio-session.svelte.ts';
	import type { GuideAxis } from './guides.ts';
	import { formatRulerValue, listRulerTicks, type RulerProjection } from './ruler-scale.ts';

	interface Range {
		start: number;
		end: number;
	}

	interface Props {
		axis: GuideAxis;
		projection: Omit<RulerProjection, 'length'>;
		range: Range | undefined;
		theme: StudioTheme;
		onguidestart: (event: PointerEvent) => void;
	}

	interface Palette {
		background: string;
		border: string;
		major: string;
		minor: string;
		label: string;
		accent: string;
		accentLabel: string;
	}

	interface Label {
		center: number;
		width: number;
		text: string;
	}

	const MAJOR_TICK = 6;
	const MINOR_TICK = 3;
	const LABEL_INSET = 7;
	const LABEL_GAP = 6;
	const BAND_OPACITY = 0.1;

	let { axis, projection, range, theme, onguidestart }: Props = $props();

	let canvas: HTMLCanvasElement | undefined = $state();
	let width = $state(0);
	let height = $state(0);

	function readPalette(element: HTMLElement): Palette {
		const style = getComputedStyle(element);
		const read = (name: string) => style.getPropertyValue(name).trim();
		return {
			background: read('--studio-chrome'),
			border: read('--studio-border'),
			major: read('--studio-text-subtle'),
			minor: read('--studio-text-disabled'),
			label: read('--studio-text-subtle'),
			accent: read('--studio-accent'),
			accentLabel: read('--studio-accent-text')
		};
	}

	function crisp(offset: number): number {
		return Math.floor(offset) + 0.5;
	}

	function overlaps(label: Label, others: readonly Label[]): boolean {
		return others.some(
			(other) => Math.abs(label.center - other.center) < (label.width + other.width) / 2 + LABEL_GAP
		);
	}

	function draw(element: HTMLCanvasElement) {
		const context = element.getContext('2d');
		if (!context) return;
		const ratio = window.devicePixelRatio || 1;
		element.width = Math.round(width * ratio);
		element.height = Math.round(height * ratio);
		context.setTransform(ratio, 0, 0, ratio, 0, 0);

		const palette = readPalette(element);
		const style = getComputedStyle(element);
		const horizontal = axis === 'x';
		const length = horizontal ? width : height;
		const thickness = horizontal ? height : width;
		const { origin, scale } = projection;

		const segment = (along: number, from: number, to: number) => {
			const position = crisp(along);
			if (horizontal) {
				context.moveTo(position, from);
				context.lineTo(position, to);
			} else {
				context.moveTo(from, position);
				context.lineTo(to, position);
			}
		};
		const fillText = (label: Label) => {
			context.save();
			if (horizontal) {
				context.translate(label.center, LABEL_INSET);
			} else {
				context.translate(LABEL_INSET, label.center);
				context.rotate(-Math.PI / 2);
			}
			context.fillText(label.text, 0, 0);
			context.restore();
		};

		context.fillStyle = palette.background;
		context.fillRect(0, 0, width, height);
		context.font = `${style.fontSize} ${style.fontFamily}`;
		context.textAlign = 'center';
		context.textBaseline = 'middle';
		context.lineWidth = 1;

		const measure = (value: number, center: number): Label => {
			const text = formatRulerValue(value);
			return { center, width: context.measureText(text).width, text };
		};

		let edgeLabels: Label[] = [];
		if (range) {
			const start = origin + range.start * scale;
			const end = origin + range.end * scale;
			context.globalAlpha = BAND_OPACITY;
			context.fillStyle = palette.accent;
			if (horizontal) context.fillRect(start, 0, end - start, thickness);
			else context.fillRect(0, start, thickness, end - start);
			context.globalAlpha = 1;
			const first = measure(range.start, start);
			const last = measure(range.end, end);
			edgeLabels = [
				{ ...first, center: start - LABEL_GAP / 2 - first.width / 2 },
				{ ...last, center: end + LABEL_GAP / 2 + last.width / 2 }
			];
		}

		const ticks = listRulerTicks({ origin, scale, length });
		for (const [major, color] of [
			[false, palette.minor],
			[true, palette.major]
		] as const) {
			context.beginPath();
			for (const tick of ticks) {
				if (tick.major !== major) continue;
				segment(tick.offset, thickness - (major ? MAJOR_TICK : MINOR_TICK), thickness);
			}
			context.strokeStyle = color;
			context.stroke();
		}

		context.fillStyle = palette.label;
		for (const tick of ticks) {
			if (!tick.major) continue;
			const label = measure(tick.value, tick.offset);
			if (!overlaps(label, edgeLabels)) fillText(label);
		}

		if (range) {
			context.beginPath();
			segment(origin + range.start * scale, 0, thickness);
			segment(origin + range.end * scale, 0, thickness);
			context.strokeStyle = palette.accent;
			context.stroke();
			context.fillStyle = palette.accentLabel;
			for (const label of edgeLabels) fillText(label);
		}

		context.beginPath();
		const edge = thickness - 0.5;
		context.moveTo(horizontal ? 0 : edge, horizontal ? edge : 0);
		context.lineTo(horizontal ? length : edge, horizontal ? edge : length);
		context.strokeStyle = palette.border;
		context.stroke();
	}

	$effect(() => {
		void theme;
		if (canvas && width > 0 && height > 0) draw(canvas);
	});
</script>

<div
	class={['ruler', axis === 'x' ? 'horizontal' : 'vertical']}
	bind:clientWidth={width}
	bind:clientHeight={height}
>
	<canvas
		bind:this={canvas}
		aria-hidden="true"
		onpointerdown={onguidestart}
		oncontextmenu={(event) => event.preventDefault()}
	></canvas>
</div>

<style>
	.ruler {
		position: relative;
		z-index: var(--studio-layer-rulers);
		min-inline-size: 0;
		min-block-size: 0;
		overflow: hidden;
		font-size: var(--studio-font-size-xs);
	}

	.horizontal {
		grid-area: top;
	}

	.vertical {
		grid-area: left;
	}

	canvas {
		position: absolute;
		inset: 0;
		display: block;
		inline-size: 100%;
		block-size: 100%;
		touch-action: none;
	}
</style>
