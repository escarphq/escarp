<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Monitor, Smartphone, Tablet } from '@lucide/svelte';
	import type { Component } from 'svelte';
	import { BREAKPOINTS } from '#lib/features/documents/layout.ts';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';

	interface Props {
		editor: CanvasEditor;
	}

	interface BreakpointOption {
		label: string;
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
	}

	const OPTIONS: Readonly<Record<Breakpoint, BreakpointOption>> = {
		wide: { label: 'Wide', icon: Monitor },
		medium: { label: 'Medium', icon: Tablet },
		compact: { label: 'Compact', icon: Smartphone }
	};

	const ORDER = [...BREAKPOINTS].reverse();

	let { editor }: Props = $props();

	const name = $props.id();
</script>

<fieldset class="breakpoint-switcher">
	<legend class="visually-hidden">Layout breakpoint</legend>
	{#each ORDER as breakpoint (breakpoint)}
		{@const { label, icon: Icon } = OPTIONS[breakpoint]}
		<label class="option">
			<input type="radio" {name} value={breakpoint} bind:group={editor.breakpoint} />
			<Icon class="option-icon" aria-hidden="true" />
			<span>{label}</span>
		</label>
	{/each}
</fieldset>

<style>
	.breakpoint-switcher {
		display: inline-flex;
		gap: var(--space-1);
		min-inline-size: 0;
		margin: 0;
		padding: var(--space-1);
		border: none;
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	.option {
		position: relative;
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		padding: var(--space-1) var(--space-2);
		border-radius: var(--radius-sm);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		cursor: pointer;
	}

	.option:has(input:checked) {
		background-color: var(--color-surface);
		box-shadow: var(--shadow-sm);
		color: var(--color-text);
	}

	.option:has(input:focus-visible) {
		outline: var(--border-width-thick) solid var(--color-focus-ring);
		outline-offset: var(--border-width-thin);
	}

	input {
		position: absolute;
		opacity: 0;
		pointer-events: none;
	}

	.option :global(.option-icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
