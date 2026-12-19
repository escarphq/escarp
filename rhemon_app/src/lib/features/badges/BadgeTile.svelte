<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import BadgeMark from './BadgeMark.svelte';
	import { BADGE_CATEGORY_LABELS, describeBadge } from './messages.ts';
	import type { BadgeSummary } from './types.ts';

	interface Props {
		badge: BadgeSummary;
		details?: Snippet;
		control?: Snippet;
	}

	let { badge, details, control }: Props = $props();

	const nameId = $props.id();
	const text = $derived(describeBadge(badge));
</script>

<article class="badge-tile" aria-labelledby={nameId}>
	<BadgeMark {badge} size="large" decorative />
	<div class="body">
		<p class="heading">
			<span id={nameId} class="name">{text.name}</span>
			<span class={['category', badge.category]}>{BADGE_CATEGORY_LABELS[badge.category]()}</span>
		</p>
		<p class="description">{text.description}</p>
		{#if details}
			<div class="details">{@render details()}</div>
		{/if}
	</div>
	{#if control}
		<div class="control">{@render control()}</div>
	{/if}
</article>

<style>
	.badge-tile {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		gap: var(--space-3);
		align-items: start;
	}

	.body {
		display: grid;
		gap: var(--space-1);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-2);
	}

	.name {
		font-weight: var(--font-weight-semibold);
	}

	.category {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.official {
		color: var(--color-brand-text);
	}

	.description,
	.details {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.control {
		align-self: center;
	}
</style>
