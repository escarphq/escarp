<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Boxes from '@lucide/svelte/icons/boxes';
	import type { Snippet } from 'svelte';
	import type { DocumentNode } from '#lib/features/documents/types.ts';
	import { resolveElement } from '../elements/registry.ts';

	interface Props {
		nodes: readonly DocumentNode[];
		actions?: Snippet;
	}

	let { nodes, actions }: Props = $props();

	const definitions = $derived(nodes.map((node) => resolveElement(node)));
	const shared = $derived(
		definitions.every((definition) => definition === definitions[0]) ? definitions[0] : undefined
	);
	const Icon = $derived(shared?.icon ?? Boxes);
	const title = $derived(nodes.length === 1 ? (shared?.label ?? '') : `${nodes.length} elements`);
	const detail = $derived.by(() => {
		if (nodes.length > 1) return shared?.label ?? 'Mixed types';
		const description = shared?.describe(nodes[0]) ?? '';
		return description === title ? '' : description;
	});
</script>

<header class="selection-header">
	<span class="icon"><Icon class="studio-icon" aria-hidden="true" /></span>
	<div class="text">
		<h2 class="title">{title}</h2>
		{#if detail}
			<p class="detail">{detail}</p>
		{/if}
	</div>
	{#if actions}
		<div class="actions">{@render actions()}</div>
	{/if}
</header>

<style>
	.selection-header {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-4);
		min-block-size: 2.75rem;
		padding: var(--studio-gap-3) var(--studio-gap-3) var(--studio-gap-3) var(--studio-gap-5);
		border-block-end: 1px solid var(--studio-border);
	}

	.icon {
		display: grid;
		flex: none;
		place-items: center;
		inline-size: var(--studio-control-height);
		block-size: var(--studio-control-height);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text-muted);
	}

	.icon :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.text {
		flex: 1;
		min-inline-size: 0;
	}

	.title {
		overflow: hidden;
		font-size: var(--studio-font-size-title);
		font-weight: var(--font-weight-semibold);
		line-height: var(--studio-line-height);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.detail {
		overflow: hidden;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.actions {
		display: flex;
		flex: none;
		gap: var(--studio-gap-1);
	}
</style>
