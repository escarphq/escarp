<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Component } from 'svelte';
	import type { CommandRegistry } from '../core/commands.ts';

	interface Props {
		commands: CommandRegistry;
		id: string;
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
		pressed?: boolean;
	}

	let { commands, id, icon: Icon, pressed }: Props = $props();

	const command = $derived(commands.get(id));
	const description = $derived(commands.describe(id));
</script>

{#if command}
	<button
		type="button"
		class="toolbar-button"
		aria-label={command.label}
		aria-pressed={pressed}
		title={description}
		disabled={!command.isAvailable()}
		onclick={() => commands.run(id)}
	>
		<Icon class="icon" aria-hidden="true" />
	</button>
{/if}

<style>
	.toolbar-button {
		display: inline-grid;
		place-items: center;
		flex: none;
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
		padding: 0;
		border: none;
		border-radius: var(--radius-md);
		background-color: transparent;
		color: var(--color-text);
		cursor: pointer;
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	.toolbar-button:hover:not(:disabled) {
		background-color: var(--color-surface-muted);
	}

	.toolbar-button:disabled {
		color: var(--color-text-muted);
		opacity: var(--studio-disabled-opacity);
		cursor: not-allowed;
	}

	.toolbar-button[aria-pressed='true'] {
		background-color: var(--color-accent);
		color: var(--color-on-accent);
	}

	.toolbar-button :global(.icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
