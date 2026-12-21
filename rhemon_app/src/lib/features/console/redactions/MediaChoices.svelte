<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import { MAX_MEDIA_PER_RESOLVE, resolvePublicMedia } from '#lib/features/media/api.ts';
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		mediaIds: readonly string[];
		onadd?: (mediaId: string) => void;
	}

	let { mediaIds, onadd }: Props = $props();

	const RESOLVE_TIMEOUT_MS = 5000;

	let media = $state.raw<DocumentMedia>({});

	onMount(async () => {
		media = await resolvePublicMedia(
			fetch,
			mediaIds.slice(0, MAX_MEDIA_PER_RESOLVE),
			AbortSignal.timeout(RESOLVE_TIMEOUT_MS)
		);
	});
</script>

<ul>
	{#each mediaIds as mediaId (mediaId)}
		{@const resolution = media[mediaId]}
		<li>
			{#if resolution?.status === 'available'}
				<img
					src={resolution.media.src}
					width={resolution.media.width}
					height={resolution.media.height}
					alt=""
				/>
			{/if}
			<code>{mediaId}</code>
			{#if onadd}
				<Button onclick={() => onadd(mediaId)}>{m.console_redaction_add_media()}</Button>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
	}

	img {
		inline-size: auto;
		max-inline-size: 100%;
		block-size: var(--size-thumbnail);
		border-radius: var(--radius-sm);
	}

	code {
		overflow-wrap: anywhere;
	}
</style>
