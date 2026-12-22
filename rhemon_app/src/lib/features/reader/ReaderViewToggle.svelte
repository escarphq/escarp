<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { BookOpenText } from '@lucide/svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		pressed: boolean;
	}

	let { pressed = $bindable() }: Props = $props();
</script>

<button
	type="button"
	class="reader-view-toggle"
	aria-pressed={pressed}
	onclick={() => (pressed = !pressed)}
>
	<BookOpenText class="icon" aria-hidden="true" />
	{m.reader_view()}
</button>

<style>
	.reader-view-toggle {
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

	.reader-view-toggle:hover {
		background-color: var(--color-surface-muted);
	}

	.reader-view-toggle[aria-pressed='true'] {
		border-color: var(--tool-pressed-border, var(--color-accent));
		background-color: var(--tool-pressed-background, var(--color-accent));
		color: var(--tool-pressed-color, var(--color-on-accent));
	}

	.reader-view-toggle[aria-pressed='true']:hover {
		border-color: var(--tool-pressed-border, var(--color-accent-hover));
		background-color: var(--tool-pressed-background, var(--color-accent-hover));
	}

	.reader-view-toggle :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
