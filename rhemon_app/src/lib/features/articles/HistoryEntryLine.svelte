<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { RevisionAuthor } from './api.ts';

	interface Props {
		author: RevisionAuthor | null;
		children: Snippet;
	}

	let { author, children }: Props = $props();
</script>

<div class="line">
	{@render children()}
	{#if author}
		<span class="author">
			<InlineMessage message={(name: string) => m.revision_author({ author: name })}>
				<ProfileLink username={author.username} />
			</InlineMessage>
		</span>
	{/if}
</div>

<style>
	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		font-variant-numeric: tabular-nums;
	}

	.author {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-variant-numeric: normal;
	}
</style>
