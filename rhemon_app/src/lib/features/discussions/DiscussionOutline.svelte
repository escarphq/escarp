<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveHelpEntryPath } from '#lib/features/help/links.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Thread } from './api.ts';
	import { describeThread } from './outline.ts';

	interface Props {
		threads: readonly Thread[];
	}

	let { threads }: Props = $props();
</script>

<p>
	<a href={resolveHelpEntryPath({ kind: 'policy', slug: 'community-guidelines' })}>
		{m.footer_community_guidelines()}
	</a>
</p>
{#if threads.length > 1}
	<nav aria-label={m.discussion_outline()}>
		<h2>{m.discussion_outline()}</h2>
		<ol>
			{#each threads as { comment } (comment.id)}
				<li><a href="#comment-{comment.id}" dir="auto">{describeThread(comment)}</a></li>
			{/each}
		</ol>
	</nav>
{/if}

<style>
	nav {
		display: none;
	}

	h2 {
		margin-block-end: var(--space-2);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-medium);
	}

	ol {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li a {
		display: block;
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	@media (width >= 67rem) {
		nav {
			display: block;
			padding-block-start: var(--space-2);
			border-block-start: var(--border-width-thin) solid var(--color-border);
		}
	}
</style>
