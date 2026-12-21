<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import RotateCw from '@lucide/svelte/icons/rotate-cw';
	import X from '@lucide/svelte/icons/x';
	import { describeUploadProgress } from '../../../media/messages.ts';
	import { getStudioSession } from '../../../session/studio-session.svelte.ts';
	import IconButton from '../../../ui/IconButton.svelte';
	import { truncationTitle } from '../../truncation-title.ts';
	import MediaThumbnail from '../../../media/view/MediaThumbnail.svelte';
	import UploadBar from '../../../media/view/UploadBar.svelte';

	const { uploads, access } = getStudioSession().media;
</script>

<ul class="uploads" aria-label={m.studio_uploads_label()}>
	{#each uploads.all as upload (upload)}
		{@const failed = upload.phase === 'failed'}
		<li class="upload">
			<span class="preview">
				<MediaThumbnail src={upload.previewUrl} broken={failed} />
			</span>
			<div class="text">
				<span class="name" {@attach truncationTitle(upload.file.name)}>{upload.file.name}</span>
				<span class={['state', { failed }]} role={failed ? 'alert' : undefined}>
					{describeUploadProgress(upload, access.state)}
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
					onclick={() => uploads.retry(upload)}
				/>
			{/if}
			{#if upload.phase !== 'processing'}
				<IconButton
					icon={X}
					label={failed ? m.studio_uploads_dismiss() : m.studio_uploads_cancel()}
					size="sm"
					onclick={() => uploads.dismiss(upload)}
				/>
			{/if}
		</li>
	{/each}
</ul>

<style>
	.uploads {
		display: grid;
		margin: 0;
		padding: var(--studio-gap-2) var(--studio-gap-3);
		border-block-end: 1px solid var(--studio-border);
		list-style: none;
	}

	.upload {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
		padding: var(--studio-gap-2);
	}

	.preview {
		flex: none;
		overflow: hidden;
		inline-size: 2rem;
		block-size: 2rem;
		margin-inline-end: var(--studio-gap-2);
		border: 1px solid var(--studio-border);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
	}

	.text {
		display: grid;
		flex: 1;
		gap: var(--studio-gap-1);
		min-inline-size: 0;
	}

	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.state {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.failed {
		color: var(--studio-danger);
	}
</style>
