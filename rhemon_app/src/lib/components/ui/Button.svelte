<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	interface Props extends HTMLButtonAttributes {
		variant?: 'primary' | 'secondary' | 'quiet';
		type?: 'button' | 'submit' | 'reset';
		pending?: boolean;
		children: Snippet;
	}

	let {
		variant = 'secondary',
		type = 'button',
		pending = false,
		class: className,
		children,
		...rest
	}: Props = $props();
</script>

<button
	{...rest}
	{type}
	class={[variant, className]}
	aria-disabled={pending ? 'true' : rest['aria-disabled']}
>
	{#if pending}
		<LoaderCircle class="pending-icon" aria-hidden="true" />
	{/if}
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

	button[aria-disabled='true'] {
		cursor: progress;
	}

	button :global(.pending-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	@media (prefers-reduced-motion: no-preference) {
		button :global(.pending-icon) {
			animation: spin var(--duration-rotation) linear infinite;
		}
	}

	@keyframes spin {
		to {
			rotate: 1turn;
		}
	}
</style>
