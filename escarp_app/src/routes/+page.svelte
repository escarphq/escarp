<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import {
		applyThemePreference,
		persistThemePreference,
		readThemePreference,
		type ThemePreference
	} from '#lib/styles/theme.ts';

	// Server and hydration render the system default; the stored choice is applied in app.html.
	let theme = $state<ThemePreference>('system');

	onMount(() => {
		theme = readThemePreference(document.documentElement);
	});

	function selectTheme(preference: ThemePreference) {
		applyThemePreference(document.documentElement, preference);
		persistThemePreference(preference);
	}
</script>

<svelte:head>
	<title>Escarp</title>
	<meta name="description" content="Escarp ist eine unabhängige, quelloffene Enzyklopädie." />
</svelte:head>

<main>
	<h1><Wordmark /></h1>
	<p>
		Eine unabhängige, quelloffene Enzyklopädie. Escarp befindet sich in einer frühen
		Entwicklungsphase.
	</p>
</main>

<footer>
	<ThemeSelector bind:value={theme} onchange={selectTheme} />
</footer>

<style>
	main,
	footer {
		max-width: var(--measure-reading);
		margin-inline: auto;
		padding-inline: var(--space-5);
	}

	main {
		display: grid;
		gap: var(--space-4);
		padding-block: var(--space-9) var(--space-7);
	}

	h1 {
		font-size: var(--font-size-4xl);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-lg);
		line-height: var(--line-height-reading);
	}

	footer {
		padding-block: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
