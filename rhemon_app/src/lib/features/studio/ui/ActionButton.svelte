<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends Omit<HTMLButtonAttributes, 'class'> {
		primary?: boolean;
		children: Snippet;
	}

	let { primary = false, type = 'button', children, ...rest }: Props = $props();
</script>

<button {type} class={['action', { primary }]} {...rest}>{@render children()}</button>

<style>
	.action {
		min-block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-5);
		border: var(--border-width-thin) solid var(--studio-border-strong);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text);
		font-weight: var(--font-weight-semibold);
	}

	.action:hover:not(:disabled) {
		background-color: var(--studio-hover);
	}

	.action.primary {
		border-color: transparent;
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
	}

	.action.primary:hover:not(:disabled) {
		background-color: color-mix(in oklab, var(--studio-accent) 90%, var(--studio-text));
	}

	.action:disabled {
		opacity: 0.55;
	}
</style>
