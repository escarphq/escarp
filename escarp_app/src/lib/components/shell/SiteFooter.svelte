<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';

	const theme = getThemePreference();

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
	}
</script>

<footer class="site-footer">
	<div class="inner">
		<p class="statement">Escarp is an independent, open-source encyclopedia.</p>
		<a class="help" href={resolve('/help')}>{HELP_MESSAGES.name}</a>
		<div class="theme">
			<span class="theme-label" aria-hidden="true">Theme</span>
			<ThemeSelector value={theme.current} onchange={selectTheme} />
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

	.help {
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

		.help {
			margin-inline-start: auto;
		}
	}
</style>
