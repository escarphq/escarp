<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		variant?: 'primary' | 'secondary' | 'quiet';
		type?: 'button' | 'submit' | 'reset';
		children: Snippet;
	}

	let {
		variant = 'secondary',
		type = 'button',
		class: className,
		children,
		...rest
	}: Props = $props();
</script>

<button {...rest} {type} class={[variant, className]}>
	{@render children()}
</button>

<style>
	button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-2);
		min-block-size: var(--size-control);
		padding-inline: var(--space-4);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	.primary {
		background-color: var(--color-action);
		color: var(--color-on-action);
	}

	.primary:hover {
		background-color: var(--color-action-hover);
	}

	.secondary {
		background-color: var(--color-surface);
		border-color: var(--color-control-border);
		color: var(--color-text);
	}

	.quiet {
		background-color: transparent;
		color: var(--color-text);
	}

	.secondary:hover,
	.quiet:hover {
		background-color: var(--color-surface-muted);
	}

	button:disabled,
	button:disabled:hover {
		background-color: var(--color-surface-muted);
		border-color: var(--color-border);
		color: var(--color-text-muted);
		cursor: not-allowed;
	}
</style>
