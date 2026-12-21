<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ActionButton from '../ui/ActionButton.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import { CROP_PRESETS, type CropPresetId } from './crop-presets.ts';
	import { MAX_SLIDER_ZOOM, type ImageCropEditor } from './image-crop-editor.svelte.ts';

	interface Props {
		crop: ImageCropEditor;
		onapply: () => void;
		oncancel: () => void;
	}

	const ZOOM_SLIDER_STEP = 0.01;
	const PERCENT = 100;

	let { crop, onapply, oncancel }: Props = $props();

	const options = CROP_PRESETS.map(({ id, label }) => ({ value: id, label: label() }));
	const sliderValue = $derived(Math.log2(Math.min(crop.zoom, MAX_SLIDER_ZOOM)));
</script>

<div class="toolbar" role="toolbar" aria-label={m.studio_crop_label()}>
	<div class="ratio">
		<SelectField
			label={m.studio_crop_aspect_ratio()}
			{options}
			value={crop.preset}
			hiddenLabel
			onchange={(preset: CropPresetId) => crop.setPreset(preset)}
		/>
	</div>
	<label class="zoom">
		<span>{m.studio_crop_zoom()}</span>
		<input
			type="range"
			min="0"
			max={Math.log2(MAX_SLIDER_ZOOM)}
			step={ZOOM_SLIDER_STEP}
			value={sliderValue}
			aria-valuetext="{Math.round(crop.zoom * PERCENT)} %"
			oninput={(event) => crop.setZoom(2 ** event.currentTarget.valueAsNumber)}
		/>
	</label>
	<ActionButton onclick={() => crop.reset()}>{m.studio_crop_reset()}</ActionButton>
	<ActionButton onclick={oncancel}>{m.studio_crop_cancel()}</ActionButton>
	<ActionButton primary onclick={onapply}>{m.studio_crop_apply()}</ActionButton>
</div>

<style>
	.toolbar {
		position: absolute;
		inset-block-start: var(--studio-gap-5);
		inset-inline-start: 50%;
		z-index: var(--studio-layer-chrome);
		display: flex;
		align-items: center;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-3);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow:
			0 0 0 1px var(--studio-border),
			var(--studio-shadow-menu);
		translate: -50% 0;
		pointer-events: auto;
	}

	.ratio {
		min-inline-size: 6rem;
	}

	.zoom {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	.zoom input {
		inline-size: 8rem;
		accent-color: var(--studio-accent);
	}
</style>
