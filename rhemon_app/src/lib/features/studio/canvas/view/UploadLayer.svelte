<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import X from '@lucide/svelte/icons/x';
	import type { CanvasUpload } from '../../media/canvas-uploads.svelte.ts';
	import { locateFigure } from '../../media/figures.ts';
	import { describeUploadProgress } from '../../media/messages.ts';
	import UploadBar from '../../media/view/UploadBar.svelte';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import IconButton from '../../ui/IconButton.svelte';

	const session = getStudioSession();
	const { editor, media } = session;

	const placed = $derived(
		session.canvasUploads.pending.flatMap((item) => {
			const area = findScreenArea(item);
			return area ? [{ item, area }] : [];
		})
	);

	function findScreenArea({ spot, size }: CanvasUpload) {
		if (typeof spot === 'string') return undefined;
		if (spot.containerId !== editor.scope || spot.breakpoint !== editor.breakpoint)
			return undefined;
		const rect = locateFigure(size, spot);
		const { x, y } = editor.toScreen(rect);
		return {
			x,
			y,
			width: rect.width * editor.screenScale,
			height: rect.height * editor.screenScale
		};
	}
</script>

{#each placed as { item, area } (item)}
	{@const { upload } = item}
	{@const failed = upload.phase === 'failed'}
	<div
		class={['upload', { failed }]}
		role="group"
		aria-label={m.studio_uploads_progress_label({ name: upload.file.name })}
		style:left="{Math.round(area.x)}px"
		style:top="{Math.round(area.y)}px"
		style:width="{Math.round(area.width)}px"
		style:height="{Math.round(area.height)}px"
		onpointerdown={(event) => event.stopPropagation()}
		ondblclick={(event) => event.stopPropagation()}
	>
		{#if upload.previewUrl !== undefined}
			<img src={upload.previewUrl} alt="" draggable="false" />
		{/if}
		<div class="card">
			<div class="text">
				<span role={failed ? 'alert' : undefined}>
					{describeUploadProgress(upload, media.access.state)}
				</span>
				{#if upload.phase === 'sending'}
					<UploadBar {upload} />
				{/if}
			</div>
			{#if upload.retryable}
				<IconButton
					icon={RotateCw}
					label={m.studio_action_try_again()}
					size="sm"
					onclick={() => media.uploads.retry(upload)}
				/>
			{/if}
			<IconButton
				icon={X}
				label={failed ? m.studio_uploads_dismiss() : m.studio_uploads_do_not_insert()}
				size="sm"
				onclick={() => media.uploads.dismiss(upload)}
			/>
		</div>
	</div>
{/each}

<style>
	.upload {
		position: absolute;
		z-index: var(--studio-layer-overlay);
		display: grid;
		place-items: center;
		outline: 1px dashed var(--studio-accent);
		background-color: color-mix(in oklab, var(--studio-panel) 60%, transparent);
	}

	.failed {
		outline-color: var(--studio-danger);
	}

	img {
		position: absolute;
		inset: 0;
		inline-size: 100%;
		block-size: 100%;
		object-fit: cover;
		opacity: 0.45;
		pointer-events: none;
	}

	.card {
		position: relative;
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		inline-size: max-content;
		min-inline-size: 9rem;
		max-inline-size: 16rem;
		padding: var(--studio-gap-2) var(--studio-gap-3) var(--studio-gap-2) var(--studio-gap-4);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow: var(--studio-shadow-menu);
		color: var(--studio-text);
		line-height: var(--line-height-snug);
	}

	.text {
		display: grid;
		flex: 1;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
	}

	.failed .text {
		color: var(--studio-danger);
	}
</style>
