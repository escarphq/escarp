<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { formatArticleDate } from '#lib/features/articles/format.ts';
	import type { RecentChange } from '#lib/features/articles/types.ts';
	import HomeSection from './HomeSection.svelte';

	interface Props {
		changes: RecentChange[];
	}

	let { changes }: Props = $props();
</script>

<HomeSection id="recent-changes" title="Recent changes">
	{#if changes.length > 0}
		<ol class="changes">
			{#each changes as change (change.slug)}
				<li>
					<time datetime={change.changedAt}>{formatArticleDate(change.changedAt)}</time>
					<a href={resolve('/articles/[slug]', { slug: change.slug })}>{change.title}</a>
					<span class="summary">{change.summary}</span>
				</li>
			{/each}
		</ol>
	{:else}
		<p class="empty">No changes yet.</p>
	{/if}
</HomeSection>

<style>
	.changes {
		padding: 0;
		list-style: none;
		font-size: var(--font-size-sm);
	}

	li {
		display: grid;
		grid-template-columns: 6.5rem minmax(0, 1fr);
		gap: 0 var(--space-3);
		padding-block: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	time {
		grid-row: span 2;
		color: var(--color-text-muted);
	}

	a {
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.summary {
		color: var(--color-text-muted);
	}

	.empty {
		color: var(--color-text-muted);
	}

	@media (width >= 48rem) {
		li {
			grid-template-columns: 6.5rem minmax(0, 10rem) minmax(0, 1fr);
		}

		time {
			grid-row: auto;
		}
	}
</style>
