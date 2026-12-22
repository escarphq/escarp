<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/studio/studio.css';
	import './editor.css';
	import type { Snippet } from 'svelte';
	import EditorHeader from '#lib/components/shell/EditorHeader.svelte';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();
</script>

<div class="shell">
	<EditorHeader />
	<main id="main-content" tabindex="-1">
		<div class="studio simple-controls simple-page">{@render children()}</div>
	</main>
</div>

<style>
	main {
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-5) var(--space-4) var(--space-7);
	}

	main:focus {
		outline: none;
	}

	.simple-page {
		display: grid;
		justify-items: start;
		gap: var(--space-4);
		max-inline-size: var(--measure-reading);
		font-size: var(--font-size-md);
	}

	.simple-page :global(h1) {
		font-size: var(--font-size-page-title);
		letter-spacing: var(--letter-spacing-tight);
	}

	.simple-page :global(a) {
		color: var(--color-accent);
	}

	@media (width >= 48rem) {
		main {
			padding-inline: var(--space-5);
		}
	}

	@media (width >= 67rem) {
		main {
			padding-inline-start: calc(
				var(--space-5) + var(--size-margin-column) + var(--gap-margin-column)
			);
		}
	}
</style>
