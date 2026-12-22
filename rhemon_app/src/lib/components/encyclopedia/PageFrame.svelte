<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		flush?: boolean;
		tabs?: Snippet;
		heading?: Snippet;
		margin?: Snippet;
		marginLabel?: string;
		children: Snippet;
	}

	let { title, flush = false, tabs, heading, margin, marginLabel, children }: Props = $props();

	const documentTitle = $derived(title ? `${title} · Rhemon` : 'Rhemon');
</script>

<svelte:head>
	<title>{documentTitle}</title>
</svelte:head>

<div class={['page-frame', { tabbed: tabs || flush }]}>
	{@render tabs?.()}
	{#if margin}
		<div class="columns">
			{#if heading}<div class="heading">{@render heading()}</div>{/if}
			{#if marginLabel}
				<aside class="margin" aria-label={marginLabel}>{@render margin()}</aside>
			{:else}
				<div class="margin">{@render margin()}</div>
			{/if}
			<div class="content">{@render children()}</div>
		</div>
	{:else}
		{#if heading}<div class="heading">{@render heading()}</div>{/if}
		<div class="content">{@render children()}</div>
	{/if}
</div>

<style>
	.page-frame {
		inline-size: 100%;
		padding-block: var(--space-5) var(--space-7);
	}

	.tabbed {
		padding-block-start: 0;
	}

	.tabbed > :is(.columns, .heading, .content):not(:first-child),
	.heading + .content {
		margin-block-start: var(--space-5);
	}

	.columns {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5) var(--gap-margin-column);
	}

	.margin {
		min-inline-size: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.heading,
	.content {
		min-inline-size: 0;
	}

	.columns > .content {
		margin-block-start: 0;
	}

	@media (width >= 67rem) {
		.columns {
			grid-template-rows: auto 1fr;
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
		}

		.margin {
			grid-area: 1 / 1 / span 2;
		}

		.columns > :is(.heading, .content) {
			grid-column: 2;
		}
	}

	@media (width < 48rem) {
		.page-frame {
			padding-block: var(--space-4) var(--space-6);
		}

		.tabbed {
			padding-block-start: 0;
		}

		.tabbed > :is(.columns, .heading, .content):not(:first-child) {
			margin-block-start: var(--space-4);
		}
	}
</style>
