<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '../studio.css';
	import type { Snippet } from 'svelte';
	import { readStoredTheme, SystemColorScheme } from '../session/studio-theme.ts';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const colorScheme = new SystemColorScheme();
</script>

<div class="studio page" data-studio-theme={colorScheme.resolve(readStoredTheme())}>
	<main class="content">
		{@render children()}
	</main>
</div>

<style>
	.page {
		position: fixed;
		inset: 0;
		display: grid;
		place-items: center;
		overflow-y: auto;
		padding: var(--studio-gap-6);
	}

	.content {
		display: grid;
		gap: var(--studio-gap-6);
		inline-size: min(30rem, 100%);
		line-height: var(--line-height-snug);
	}

	.content :global(h1) {
		font-size: var(--font-size-lg);
	}

	.content :global(a:not([class])) {
		color: var(--studio-accent-text);
	}
</style>
