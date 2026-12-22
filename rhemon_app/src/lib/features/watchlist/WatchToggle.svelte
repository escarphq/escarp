<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Eye from '@lucide/svelte/icons/eye';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleWatch } from './article-watch.svelte.ts';

	interface Props {
		watch: ArticleWatch;
	}

	let { watch }: Props = $props();

	const Icon = $derived(watch.pending ? LoaderCircle : Eye);
</script>

<button
	type="button"
	class={['watch-toggle', { pending: watch.pending }]}
	aria-pressed={watch.watching === true}
	aria-disabled={watch.pending ? 'true' : undefined}
	onclick={() => void watch.toggle()}
>
	<Icon class="watch-icon" aria-hidden="true" />
	{watch.watching ? m.watchlist_watching() : m.watchlist_watch()}
</button>

<style>
	.watch-toggle {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control-sm);
		padding-inline: var(--tool-padding, var(--space-3));
		border: var(--border-width-thin) solid var(--tool-border, var(--color-control-border));
		border-radius: var(--radius-md);
		background-color: var(--tool-background, var(--color-surface));
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--tool-weight, var(--font-weight-medium));
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	.watch-toggle:hover {
		background-color: var(--color-surface-muted);
	}

	.watch-toggle[aria-pressed='true'] {
		border-color: var(--tool-pressed-border, var(--color-accent));
		background-color: var(--tool-pressed-background, var(--color-surface));
		color: var(--tool-pressed-color, var(--color-accent));
	}

	.watch-toggle[aria-disabled='true'] {
		cursor: progress;
	}

	.watch-toggle :global(.watch-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	@media (prefers-reduced-motion: no-preference) {
		.pending :global(.watch-icon) {
			animation: spin var(--duration-rotation) linear infinite;
		}
	}

	@media (forced-colors: active) {
		.watch-toggle[aria-pressed='true'] {
			border-color: Highlight;
		}
	}

	@keyframes spin {
		to {
			rotate: 1turn;
		}
	}
</style>
