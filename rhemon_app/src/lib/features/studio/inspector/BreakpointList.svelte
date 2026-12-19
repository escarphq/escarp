<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import { BREAKPOINT_LABELS } from '../session/studio-session.svelte.ts';
	import { BREAKPOINT_ICONS, type BreakpointItem } from './breakpoints.ts';

	interface Props {
		label: string;
		items: readonly BreakpointItem[];
		active: Breakpoint;
		onselect: (breakpoint: Breakpoint) => void;
	}

	let { label, items, active, onselect }: Props = $props();
</script>

<ul class="breakpoint-list" aria-label={label}>
	{#each items as item (item.breakpoint)}
		{@const Icon = BREAKPOINT_ICONS[item.breakpoint]}
		<li>
			<button
				type="button"
				class={['row', { active: item.breakpoint === active }]}
				aria-current={item.breakpoint === active || undefined}
				onclick={() => onselect(item.breakpoint)}
			>
				<Icon class="studio-icon" aria-hidden="true" />
				<span class="name">{BREAKPOINT_LABELS[item.breakpoint]}</span>
				<span class={['detail', { muted: item.muted }]}>{item.detail}</span>
			</button>
		</li>
	{/each}
</ul>

<style>
	.breakpoint-list {
		display: grid;
		gap: var(--studio-gap-1);
		margin: 0 calc(-1 * var(--studio-gap-3));
		padding: 0;
		list-style: none;
	}

	.row {
		display: grid;
		grid-template-columns: var(--studio-icon-size) auto minmax(0, 1fr);
		align-items: center;
		gap: var(--studio-gap-4);
		inline-size: 100%;
		block-size: var(--studio-field-height);
		padding-inline: var(--studio-gap-3);
		border-radius: var(--studio-radius);
		color: var(--studio-text-muted);
		text-align: start;
	}

	.row :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.row:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.active,
	.active:hover {
		background-color: var(--studio-raised);
		color: var(--studio-text);
	}

	.active .detail {
		color: var(--studio-text-muted);
	}

	.name {
		font-weight: var(--font-weight-medium);
	}

	.detail {
		overflow: hidden;
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		text-align: end;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.muted {
		color: var(--studio-text-subtle);
	}
</style>
