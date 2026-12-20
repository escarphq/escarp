<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';

	interface Props {
		title: string;
		heading?: string;
		headingElement?: HTMLHeadingElement;
		lead?: Snippet;
		aside?: Snippet;
		children: Snippet;
	}

	let {
		title,
		heading = title,
		headingElement = $bindable(),
		lead,
		aside,
		children
	}: Props = $props();

	const headingId = $props.id();
</script>

<PageLayout {title}>
	<div class={['auth-page', { 'has-aside': Boolean(aside) }]}>
		<section class="primary" aria-labelledby={headingId}>
			<header>
				<h1 id={headingId} tabindex="-1" bind:this={headingElement}>{heading}</h1>
				{#if lead}
					<div class="lead">{@render lead()}</div>
				{/if}
			</header>
			{@render children()}
		</section>
		{#if aside}
			<aside>
				{@render aside()}
			</aside>
		{/if}
	</div>
</PageLayout>

<style>
	.auth-page {
		display: grid;
		gap: var(--space-7);
		max-inline-size: var(--size-auth-column);
		margin-inline: auto;
		padding-block-start: var(--space-4);
	}

	.primary {
		display: grid;
		gap: var(--space-5);
		align-content: start;
	}

	header {
		display: grid;
		gap: var(--space-3);
		padding-block-end: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h1 {
		font-size: var(--font-size-3xl);
		letter-spacing: var(--letter-spacing-tight);
		overflow-wrap: anywhere;
	}

	h1:focus {
		outline: none;
	}

	.lead {
		display: grid;
		gap: var(--space-2);
		color: var(--color-text-muted);
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
	}

	aside {
		align-self: start;
		display: grid;
		gap: var(--space-3);
		padding-block: var(--space-4);
		border-block: var(--border-width-thin) solid var(--color-border);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	aside :global(h2) {
		color: var(--color-text);
		font-size: var(--font-size-md);
	}

	aside :global(* + h2) {
		margin-block-start: var(--space-3);
	}

	aside :global(ul) {
		display: grid;
		gap: var(--space-2);
		padding-inline-start: var(--space-4);
	}

	@media (width >= 56rem) {
		.has-aside {
			grid-template-columns: minmax(0, var(--size-auth-column)) var(--size-auth-aside);
			gap: var(--space-8);
			max-inline-size: none;
			justify-content: center;
		}

		.has-aside aside {
			margin-block-start: calc(var(--font-size-3xl) + var(--space-5));
		}
	}
</style>
