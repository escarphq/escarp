<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { MediaUpload } from '../media-uploads.svelte.ts';

	interface Props {
		upload: MediaUpload;
	}

	let { upload }: Props = $props();
</script>

<progress
	max="1"
	value={upload.progress}
	aria-label={m.studio_uploads_progress_label({ name: upload.file.name })}
></progress>

<style>
	progress {
		inline-size: 100%;
		block-size: var(--studio-gap-1);
		border: 0;
		border-radius: var(--radius-full);
		background-color: var(--studio-pressed);
		appearance: none;
	}

	progress::-webkit-progress-bar {
		border-radius: var(--radius-full);
		background-color: var(--studio-pressed);
	}

	progress::-webkit-progress-value {
		border-radius: var(--radius-full);
		background-color: var(--studio-accent);
	}

	progress::-moz-progress-bar {
		border-radius: var(--radius-full);
		background-color: var(--studio-accent);
	}
</style>
