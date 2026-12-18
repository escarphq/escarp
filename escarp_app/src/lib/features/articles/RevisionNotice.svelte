<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { History } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import type { RevisionInfo } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';

	interface Props {
		slug: string;
		revision: RevisionInfo;
		isCurrent: boolean;
	}

	let { slug, revision, isCurrent }: Props = $props();
</script>

<section class={['revision-notice', { old: !isCurrent }]} aria-labelledby="revision-notice-title">
	<History class="icon" aria-hidden="true" />
	<div class="body">
		<h2 id="revision-notice-title">
			{isCurrent ? 'This is the current revision' : 'You are viewing an old revision'}
		</h2>
		<p>
			Published
			<time datetime={revision.createdAt}>
				{formatRevisionTimestamp(revision.createdAt)}
			</time>{revision.author ? ` by ${revision.author.username}` : ''}.
			{#if !isCurrent}
				It may differ significantly from the current version of this article.
			{/if}
		</p>
		{#if revision.summary}
			<p class="summary">Summary: {revision.summary}</p>
		{/if}
		<p class="links">
			<a href={resolve('/articles/[slug]', { slug })}>
				{isCurrent ? 'Read the article' : 'Go to the current revision'}
			</a>
			<a href={resolve('/articles/[slug]/history', { slug })}>Revision history</a>
		</p>
	</div>
</section>

<style>
	.revision-notice {
		display: flex;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-inline-start-width: var(--border-width-thick);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		font-size: var(--font-size-sm);
	}

	.old {
		border-color: var(--color-warning);
	}

	.revision-notice :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-accent);
	}

	.old :global(.icon) {
		color: var(--color-warning);
	}

	.body {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	h2 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-normal);
	}

	.summary {
		overflow-wrap: anywhere;
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-4);
		margin-block-start: var(--space-1);
	}

	.links a {
		font-weight: var(--font-weight-medium);
	}
</style>
