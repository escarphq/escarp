<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Award } from '@lucide/svelte';
	import { findBadgeIcon } from './icons.ts';
	import { describeBadge } from './messages.ts';
	import type { BadgeSummary } from './types.ts';

	interface Props {
		badge: BadgeSummary;
		size?: 'inline' | 'large';
		decorative?: boolean;
	}

	let { badge, size = 'inline', decorative = false }: Props = $props();

	const icon = $derived(findBadgeIcon(badge.id));
	const text = $derived(describeBadge(badge));
	const tooltip = $derived(`${text.name}: ${text.description}`);
</script>

{#if icon}
	<img
		class={['badge-mark', size]}
		src={icon}
		alt={decorative ? '' : text.name}
		title={decorative ? undefined : tooltip}
		width="24"
		height="24"
		draggable="false"
	/>
{:else}
	<span
		class={['badge-mark', 'fallback', size]}
		role={decorative ? undefined : 'img'}
		aria-label={decorative ? undefined : text.name}
		aria-hidden={decorative ? 'true' : undefined}
		title={decorative ? undefined : tooltip}
	>
		<Award aria-hidden="true" />
	</span>
{/if}

<style>
	.badge-mark {
		flex: none;
		display: inline-block;
		vertical-align: middle;
	}

	.inline {
		inline-size: 1.125em;
		block-size: 1.125em;
	}

	.large {
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
	}

	.fallback {
		color: var(--color-text-muted);
	}

	.fallback :global(svg) {
		inline-size: 100%;
		block-size: 100%;
	}
</style>
