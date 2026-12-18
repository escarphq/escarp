<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Lock } from '@lucide/svelte';
	import type { CanvasEditor } from './canvas-editor.svelte.ts';

	interface Props {
		editor: CanvasEditor;
	}

	let { editor }: Props = $props();

	const BREAKPOINT_NAMES = { wide: 'Wide', medium: 'Medium', compact: 'Compact' } as const;

	const hint = $derived.by(() => {
		const name = BREAKPOINT_NAMES[editor.breakpoint];
		if (editor.layoutMode === 'inherited' && editor.layout) {
			return `${name} screens reuse the ${editor.layout.source} layout. This preview is read-only.`;
		}
		if (editor.layoutMode === 'flow') {
			return `${name} screens show the article as a flow in reading order. This preview is read-only.`;
		}
		return undefined;
	});
</script>

<p class={['layout-hint', { 'visually-hidden': !hint }]} role="status">
	{#if hint}
		<Lock class="icon" aria-hidden="true" />
		{hint}
	{:else}
		Editing the {editor.breakpoint} layout.
	{/if}
</p>

<style>
	.layout-hint {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-surface);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.layout-hint :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}
</style>
