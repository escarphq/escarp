<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import AccountLinks from './AccountLinks.svelte';

	interface Props {
		document?: Snippet;
		tools?: Snippet;
	}

	let { document, tools }: Props = $props();
</script>

<header class="editor-header">
	<div class="application-bar">
		<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
			<Wordmark aria-hidden="true" />
		</a>
		{#if document}<div class="document">{@render document()}</div>{/if}
		<div class="account"><AccountLinks /></div>
	</div>
	{@render tools?.()}
</header>

<style>
	.editor-header {
		--size-brand-row: var(--size-control-lg);

		position: sticky;
		inset-block-start: calc(-1 * var(--size-brand-row));
		z-index: var(--layer-header);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
		color: var(--color-text);
	}

	:global(:root:has(.editor-header)) {
		scroll-padding-block-start: 7rem;
	}

	.application-bar {
		display: grid;
		grid-template-rows: var(--size-brand-row) auto;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: center;
		column-gap: var(--space-4);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	.brand {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		font-size: 2rem;
	}

	.document {
		grid-row: 2;
		grid-column: 1 / -1;
		min-inline-size: 0;
	}

	.account {
		justify-self: end;
		min-inline-size: 0;
	}

	@media (width >= 48rem) {
		.editor-header {
			inset-block-start: 0;
		}

		.application-bar {
			grid-template-rows: var(--size-header);
			grid-template-columns: auto minmax(0, 1fr) auto;
			column-gap: var(--space-5);
			padding-inline: var(--space-5);
		}

		.document {
			grid-row: 1;
			grid-column: 2;
		}

		.account {
			grid-column: 3;
		}
	}

	@media (width >= 67rem) {
		.application-bar {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr) auto;
		}

		.document {
			margin-inline-start: calc(var(--gap-margin-column) - var(--space-5));
		}
	}

	@media (height < 24rem) {
		.editor-header {
			position: relative;
			inset-block-start: 0;
		}
	}
</style>
