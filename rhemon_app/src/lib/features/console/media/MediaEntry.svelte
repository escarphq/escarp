<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import type { ResolvedMedia } from '#lib/features/reader/media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import StateMark from '../StateMark.svelte';
	import type { ModeratedMedia } from './api.ts';
	import {
		describeContentType,
		describeDimensions,
		describeMediaStatus,
		describeMediaVisibility,
		describeRemovalReason,
		describeUsage,
		formatByteSize
	} from './labels.ts';

	interface Props {
		media: ModeratedMedia;
		preview: ResolvedMedia | null;
		onowner: () => void;
		onremove: () => void;
	}

	let { media, preview, onowner, onremove }: Props = $props();
</script>

<div class="media">
	{#if preview}
		<img src={preview.src} width={preview.width} height={preview.height} alt="" />
	{/if}
	<div class="content">
		<div class="heading">
			<code>{media.id}</code>
			<StateMark
				label={describeMediaStatus(media.status)}
				emphasized={media.status === 'removed' || media.status === 'failed'}
			/>
			<StateMark label={describeMediaVisibility(media.visibility)} />
			{#if media.released}
				<StateMark label={m.console_media_released()} />
			{/if}
		</div>
		<dl>
			<div>
				<dt>{m.console_media_owner()}</dt>
				<dd><ProfileLink username={media.owner.username} /></dd>
			</div>
			<div>
				<dt>{m.console_media_created()}</dt>
				<dd><time datetime={media.createdAt}>{formatRecordTime(media.createdAt)}</time></dd>
			</div>
			<div>
				<dt>{m.console_media_type()}</dt>
				<dd>{describeContentType(media.contentType)}</dd>
			</div>
			<div>
				<dt>{m.console_media_size()}</dt>
				<dd>{formatByteSize(media.byteSize)}</dd>
			</div>
			<div>
				<dt>{m.console_media_dimensions()}</dt>
				<dd>{describeDimensions(media)}</dd>
			</div>
			<div>
				<dt>{m.console_media_used_by()}</dt>
				<dd>{describeUsage(media)}</dd>
			</div>
			{#if media.removedAt}
				<div>
					<dt>{m.console_media_removed_at()}</dt>
					<dd><time datetime={media.removedAt}>{formatRecordTime(media.removedAt)}</time></dd>
				</div>
			{/if}
			{#if media.removalReason}
				<div>
					<dt>{m.console_media_removal_reason()}</dt>
					<dd>{describeRemovalReason(media.removalReason)}</dd>
				</div>
			{/if}
		</dl>
		<div class="actions">
			<Button variant="quiet" onclick={onowner}>
				{m.console_media_by_owner({ username: media.owner.username })}
			</Button>
			{#if media.status !== 'removed'}
				<Button onclick={onremove}>{m.console_media_remove()}</Button>
			{/if}
		</div>
	</div>
</div>

<style>
	.media {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3) var(--space-4);
	}

	img {
		flex: none;
		inline-size: auto;
		max-inline-size: 100%;
		block-size: var(--size-thumbnail);
		border-radius: var(--radius-sm);
		object-fit: cover;
	}

	.content {
		display: grid;
		flex: 1 1 var(--size-drawer);
		gap: var(--space-2);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.heading,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
	}

	code {
		font-size: var(--font-size-sm);
	}

	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}
</style>
