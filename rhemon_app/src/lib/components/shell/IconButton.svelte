<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		label: string;
		element?: HTMLButtonElement;
		children: Snippet;
	}

	let { label, element = $bindable(), class: className, children, ...rest }: Props = $props();
</script>

<button
	bind:this={element}
	{...rest}
	type="button"
	class={['icon-button', className]}
	aria-label={label}
	title={label}
>
	{@render children()}
</button>

<style>
	.icon-button {
		display: inline-grid;
		place-items: center;
		flex: none;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		padding: 0;
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		background-color: transparent;
		color: var(--color-text-muted);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	.icon-button:hover {
		border-color: var(--color-border);
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.icon-button :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
