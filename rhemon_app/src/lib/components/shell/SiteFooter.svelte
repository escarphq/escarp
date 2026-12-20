<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import LanguageMenu from '#lib/components/ui/LanguageMenu.svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { resolveHelpEntryPath, resolveHelpHomePath } from '#lib/features/help/links.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';

	const theme = getThemePreference();

	const LINKS = [
		{
			label: m.footer_about,
			href: resolveHelpEntryPath({ kind: 'article', slug: 'what-is-rhemon' })
		},
		{
			label: m.footer_inclusion,
			href: resolveHelpEntryPath({ kind: 'policy', slug: 'what-belongs-on-rhemon' })
		},
		{
			label: m.footer_licensing,
			href: resolveHelpEntryPath({ kind: 'policy', slug: 'content-licensing' })
		},
		{ label: m.footer_help, href: resolveHelpHomePath() }
	];

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
	}
</script>

<footer class="site-footer">
	<div class="inner">
		<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
			<Wordmark aria-hidden="true" />
		</a>
		<p class="statement">{m.footer_statement()}</p>
		<nav class="links" aria-label={m.footer_navigation()}>
			<ul>
				{#each LINKS as { label, href } (href)}
					<li><a {href}>{label()}</a></li>
				{/each}
			</ul>
		</nav>
		<div class="preferences">
			<LanguageMenu />
			<ThemeSelector value={theme.current} onchange={selectTheme} />
		</div>
	</div>
</footer>

<style>
	.site-footer {
		border-block-start: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
	}

	.inner {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-6) var(--space-4);
	}

	.brand {
		display: flex;
		justify-self: start;
		color: var(--color-text);
		font-size: var(--font-size-2xl);
	}

	.statement {
		margin-block-start: calc(-1 * var(--space-3));
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, max(10rem, 40%)), 1fr));
		gap: var(--space-1) var(--space-4);
		padding: 0;
		list-style: none;
	}

	.links a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		text-decoration: none;
	}

	.links a:hover {
		text-decoration: underline;
	}

	.preferences {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	@media (width >= 48rem) {
		.inner {
			grid-template-columns: auto 1fr auto;
			align-items: center;
			gap: var(--space-4) var(--space-6);
			padding-inline: var(--space-5);
		}

		.statement {
			grid-area: 2 / 1 / auto / span 2;
			margin: 0;
		}

		.links {
			grid-area: 1 / 2 / auto / span 2;
		}

		ul {
			display: flex;
			flex-wrap: wrap;
			justify-content: flex-end;
			gap: var(--space-1) var(--space-5);
		}

		.preferences {
			grid-area: 2 / 3;
			justify-content: flex-end;
			padding: 0;
			border: none;
		}
	}
</style>
