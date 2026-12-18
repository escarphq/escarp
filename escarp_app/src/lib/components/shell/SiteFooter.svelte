<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import {
		applyThemePreference,
		persistThemePreference,
		readThemePreference,
		type ThemePreference
	} from '#lib/styles/theme.ts';

	let theme = $state<ThemePreference>('system');

	onMount(() => {
		theme = readThemePreference(document.documentElement);
	});

	function selectTheme(preference: ThemePreference) {
		applyThemePreference(document.documentElement, preference);
		persistThemePreference(preference);
	}
</script>

<footer class="site-footer">
	<div class="inner">
		<p class="statement">Escarp is an independent, open-source encyclopedia.</p>
		<div class="theme">
			<span class="theme-label" aria-hidden="true">Theme</span>
			<ThemeSelector bind:value={theme} onchange={selectTheme} />
		</div>
	</div>
</footer>

<style>
	.site-footer {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.inner {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4) var(--space-6);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-6) var(--space-4);
	}

	.statement {
		max-inline-size: 40ch;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.theme {
		display: flex;
		align-items: center;
		gap: var(--space-3);
	}

	.theme-label {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width >= 48rem) {
		.inner {
			padding-inline: var(--space-5);
		}
	}
</style>
