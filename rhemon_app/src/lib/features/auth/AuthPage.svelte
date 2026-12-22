<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';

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

<PageFrame {title}>
	<div class="auth-page">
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
			<div class="notes">
				{@render aside()}
			</div>
		{/if}
	</div>
</PageFrame>

<style>
	.auth-page {
		display: grid;
		gap: var(--space-6);
		inline-size: min(100%, var(--size-auth-column));
		margin-inline: auto;
		padding-block-start: var(--space-5);
	}

	.primary {
		display: grid;
		gap: var(--space-5);
		align-content: start;
		min-inline-size: 0;
	}

	header {
		display: grid;
		gap: var(--space-2);
	}

	h1 {
		font-size: var(--font-size-page-title);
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
		font-size: var(--font-size-sm);
		overflow-wrap: break-word;
	}

	.primary :global(.alternate) {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.notes {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		overflow-wrap: break-word;
	}

	.notes :global(h2) {
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-normal);
	}

	.notes :global(* + h2) {
		margin-block-start: var(--space-4);
	}

	.notes :global(ul) {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-4);
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}
</style>
