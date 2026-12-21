<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		getCropCenter,
		getCropZoom,
		measureCropPixels,
		resolveImageCrop,
		resolveImageFit
	} from '#lib/features/documents/image-crop.ts';
	import type { DocumentNode, ImageFit, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import NumberField from '../ui/NumberField.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import Segmented from '../ui/Segmented.svelte';
	import {
		fitFrameToImage,
		readFigureCrop,
		resetFigureCrop,
		setFigureCropCenter,
		setFigureCropZoom,
		setFigureFit
	} from './figure-image-actions.ts';
	import { formatAspectRatio } from './media-size.ts';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	const PERCENT = 100;
	const MAX_ZOOM_PERCENT = 10000;

	let { id, node }: Props = $props();

	const session = getStudioSession();
	const { editor, crop: cropEditor } = session;

	const FIT_OPTIONS = [
		{ value: 'cover', label: m.studio_figure_fit_cover() },
		{ value: 'contain', label: m.studio_figure_fit_contain() }
	] as const;

	const media = $derived(
		typeof node.media === 'string' ? session.media.store.resolve(node.media) : undefined
	);
	const source = $derived(
		typeof node.media === 'string' ? session.media.store.find(node.media) : undefined
	);
	const original = $derived(
		source?.kind === 'available' && source.media.width && source.media.height
			? { width: source.media.width, height: source.media.height }
			: undefined
	);
	const ratio = $derived(media ? formatAspectRatio(media.width, media.height) : undefined);
	const crop = $derived(resolveImageCrop(node.crop));
	const fit = $derived(resolveImageFit(node.fit));
	const current = $derived(readFigureCrop(editor, id));
	const center = $derived(getCropCenter(current));
	const visible = $derived(original ? measureCropPixels(current, original) : undefined);
	const cropping = $derived(cropEditor.id === id);
	const cropReason = $derived(
		cropEditor.canStart(id) ? undefined : m.studio_command_crop_image_reason()
	);
	const frameReason = $derived(editor.editable ? undefined : session.freeLayoutReason());

	function changeFit(value: ImageFit) {
		setFigureFit(editor, id, value);
	}

	function fitFrame() {
		if (media) fitFrameToImage(editor, id, media.width / media.height);
	}
</script>

<PanelSection title={m.studio_inspector_image()}>
	{#if media}
		<PropertyList
			properties={[
				{ label: m.studio_figure_source_size(), value: `${media.width} × ${media.height} px` },
				{
					label: m.studio_figure_aspect_ratio(),
					value: ratio ?? m.studio_document_unknown(),
					muted: ratio === undefined
				},
				...(visible && crop
					? [
							{
								label: m.studio_figure_visible_part(),
								value: `${visible.width} × ${visible.height} px`
							}
						]
					: [])
			]}
		/>
		<Segmented
			label={m.studio_figure_fit()}
			options={FIT_OPTIONS}
			value={fit}
			disabled={cropping}
			onchange={changeFit}
		/>
		<p class="note">{m.studio_figure_crop_original()}</p>
		{#if cropping}
			<p class="note">{m.studio_figure_cropping()}</p>
			<ActionButton primary onclick={() => cropEditor.finish(true)}>
				{m.studio_crop_apply()}
			</ActionButton>
		{:else}
			<ActionButton
				disabled={cropReason !== undefined || editor.readerPreview}
				title={cropReason}
				onclick={() => session.startCrop(id)}
			>
				{m.studio_command_crop_image()}
			</ActionButton>
			<div class="grid">
				<NumberField
					label={m.studio_crop_zoom()}
					prefix="Z"
					value={Math.round(getCropZoom(current) * PERCENT)}
					unit="%"
					min={PERCENT}
					max={MAX_ZOOM_PERCENT}
					step={10}
					largeStep={100}
					oncommit={(value: number) => setFigureCropZoom(editor, id, value / PERCENT)}
				/>
				<span aria-hidden="true"></span>
				<NumberField
					label={m.studio_figure_crop_position_x()}
					prefix="X"
					value={center.x * PERCENT}
					unit="%"
					min={0}
					max={PERCENT}
					precision={1}
					oncommit={(value: number) => setFigureCropCenter(editor, id, 'x', value / PERCENT)}
				/>
				<NumberField
					label={m.studio_figure_crop_position_y()}
					prefix="Y"
					value={center.y * PERCENT}
					unit="%"
					min={0}
					max={PERCENT}
					precision={1}
					oncommit={(value: number) => setFigureCropCenter(editor, id, 'y', value / PERCENT)}
				/>
			</div>
			<ActionButton disabled={frameReason !== undefined} title={frameReason} onclick={fitFrame}>
				{m.studio_figure_fit_frame()}
			</ActionButton>
			<ActionButton disabled={crop === undefined} onclick={() => resetFigureCrop(editor, id)}>
				{m.studio_figure_reset_crop()}
			</ActionButton>
		{/if}
	{:else}
		<p class="note">{m.studio_figure_not_available()}</p>
	{/if}
	<ActionButton disabled={cropping} onclick={() => session.openMediaLibrary()}>
		{m.studio_figure_replace()}
	</ActionButton>
</PanelSection>

<style>
	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--studio-gap-3);
	}
</style>
