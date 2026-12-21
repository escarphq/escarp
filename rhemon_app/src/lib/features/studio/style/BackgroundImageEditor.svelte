<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Blend from '@lucide/svelte/icons/blend';
	import Scaling from '@lucide/svelte/icons/scaling';
	import { BACKGROUND_IMAGE_DEFAULTS, STYLE_LIMITS } from '#lib/features/documents/node-style.ts';
	import type { BackgroundFit, BackgroundImage } from '#lib/features/documents/types.ts';
	import type { Point } from '../canvas/geometry.ts';
	import {
		describeAbsentMedia,
		describeCondition,
		isReleasable,
		readMedia
	} from '../media/media-state.ts';
	import MediaStatus from '../media/view/MediaStatus.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import PointFields from './PointFields.svelte';
	import PointPad from './PointPad.svelte';

	interface Props {
		image: BackgroundImage;
		onchoose: () => void;
		onpreview: (patch: Partial<BackgroundImage>) => void;
		oncancel: () => void;
		oncommit: (patch: Partial<BackgroundImage>, field?: string) => void;
	}

	const PERCENT = 100;
	const FITS: readonly { value: BackgroundFit; label: string }[] = [
		{ value: 'cover', label: m.studio_background_fit_cover() },
		{ value: 'contain', label: m.studio_background_fit_contain() },
		{ value: 'tile', label: m.studio_background_fit_tile() }
	];

	let { image, onchoose, onpreview, oncancel, oncommit }: Props = $props();

	const session = getStudioSession();
	const { store } = session.media;

	const entry = $derived(store.find(image.media));
	const media = $derived(readMedia(entry));
	const condition = $derived(media && describeCondition(media));
	const releasable = $derived(media !== undefined && isReleasable(media));
	const resolved = $derived(store.resolve(image.media));
	const x = $derived(image.x ?? BACKGROUND_IMAGE_DEFAULTS.x);
	const y = $derived(image.y ?? BACKGROUND_IMAGE_DEFAULTS.y);
	const minScale = $derived(image.fit === 'cover' ? 1 : STYLE_LIMITS.imageScale.min);
	const scale = $derived(Math.max(image.scale ?? BACKGROUND_IMAGE_DEFAULTS.scale, minScale));
	const opacity = $derived(image.opacity ?? BACKGROUND_IMAGE_DEFAULTS.opacity);

	function changeFit(fit: BackgroundFit) {
		oncommit(fit === 'cover' && scale < 1 ? { fit, scale: 1 } : { fit });
	}
</script>

{#if resolved}
	<PointPad
		{x}
		{y}
		aspectRatio={resolved.width / resolved.height}
		onpreview={(point: Point) => onpreview({ ...point })}
		{oncancel}
		oncommit={(point: Point) => oncommit({ ...point })}
	>
		<img src={resolved.src} alt="" draggable="false" />
	</PointPad>
{/if}
{#if condition}
	<MediaStatus {condition} />
	{#if releasable}
		<p class="note">{condition.detail}</p>
	{/if}
{:else}
	<p class="note">{describeAbsentMedia(entry)}</p>
{/if}
<div class="actions">
	<ActionButton onclick={onchoose}>{m.studio_figure_replace()}</ActionButton>
	<ActionButton onclick={() => session.openMedia(image.media)}>
		{m.studio_figure_show_details()}
	</ActionButton>
	{#if releasable}
		<ActionButton onclick={() => (session.mediaDialog = { kind: 'release', mediaId: image.media })}>
			{m.studio_action_release()}
		</ActionButton>
	{/if}
</div>
<Segmented
	label={m.studio_background_fit()}
	options={FITS}
	value={image.fit}
	onchange={changeFit}
/>
<PointFields
	label={m.studio_background_focus()}
	{x}
	{y}
	onpreview={(point: Point) => onpreview({ ...point })}
	{oncancel}
	oncommit={(point: Point) => oncommit({ ...point }, 'image-focus')}
/>
<FieldRow label={m.studio_background_scale()}>
	<NumberField
		label={m.studio_background_scale()}
		icon={Scaling}
		value={scale * PERCENT}
		unit="%"
		min={minScale * PERCENT}
		max={STYLE_LIMITS.imageScale.max * PERCENT}
		onpreview={(value: number) => onpreview({ scale: value / PERCENT })}
		{oncancel}
		oncommit={(value: number) => oncommit({ scale: value / PERCENT }, 'image-scale')}
	/>
</FieldRow>
<FieldRow label={m.studio_background_opacity()}>
	<NumberField
		label={m.studio_background_opacity()}
		icon={Blend}
		value={opacity * PERCENT}
		unit="%"
		min={0}
		max={PERCENT}
		onpreview={(value: number) => onpreview({ opacity: value / PERCENT })}
		{oncancel}
		oncommit={(value: number) => oncommit({ opacity: value / PERCENT }, 'image-opacity')}
	/>
</FieldRow>

<style>
	img {
		display: block;
		inline-size: 100%;
		block-size: 100%;
		border-radius: inherit;
		object-fit: cover;
	}

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
	}
</style>
