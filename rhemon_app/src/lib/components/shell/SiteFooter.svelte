<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import LanguageMenu from '#lib/components/ui/LanguageMenu.svelte';
	import ThemeSelector from '#lib/components/ui/ThemeSelector.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';
	import {
		listFooterGroups,
		listLegalLinks,
		REPOSITORY_URL,
		type FooterLink
	} from './footer-links.ts';
	import GitHubMark from './GitHubMark.svelte';

	const footerId = $props.id();
	const theme = getThemePreference();
	const groups = listFooterGroups();
	const legalLinks = listLegalLinks();

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
	}
</script>

{#snippet footerLink(link: FooterLink)}
	{#if link.external}
		<a class="link" href={link.href} rel="external">{link.label()}</a>
	{:else}
		<a class="link" href={link.href}>{link.label()}</a>
	{/if}
{/snippet}

<footer class="site-footer">
	<div class="inner">
		<div class="introduction">
			<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
				<Wordmark aria-hidden="true" />
			</a>
			<p class="statement">{m.footer_statement()}</p>
		</div>
		<nav class="groups" aria-label={m.footer_navigation()}>
			{#each groups as { title, links }, index (title)}
				<div>
					<h2 id="{footerId}-{index}">{title()}</h2>
					<ul aria-labelledby="{footerId}-{index}">
						{#each links as link (link.label)}
							<li>{@render footerLink(link)}</li>
						{/each}
					</ul>
				</div>
			{/each}
		</nav>
		<div class="bar">
			{#if legalLinks.length > 0}
				<ul class="legal">
					{#each legalLinks as link (link.label)}
						<li>{@render footerLink(link)}</li>
					{/each}
				</ul>
			{/if}
			<div class="tools">
				<a class="repository" href={REPOSITORY_URL} rel="external" aria-label={m.footer_github()}>
					<GitHubMark />
				</a>
				<div class="preferences">
					<LanguageMenu />
					<ThemeSelector value={theme.current} onchange={selectTheme} />
				</div>
			</div>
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
		gap: var(--space-6) var(--space-7);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-7) var(--space-4) var(--space-5);
	}

	.introduction {
		display: grid;
		align-content: start;
		gap: var(--space-3);
	}

	.brand {
		display: flex;
		justify-self: start;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		font-size: var(--font-size-2xl);
	}

	.statement {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		text-wrap: balance;
	}

	.groups {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(min(100%, var(--size-footer-group)), 1fr));
		gap: var(--space-5) var(--space-4);
	}

	h2 {
		margin-block-end: var(--space-1);
		font-size: var(--font-size-sm);
		letter-spacing: normal;
		line-height: var(--line-height-normal);
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.link {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
		hyphens: auto;
		text-decoration: none;
	}

	.link:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.bar {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-5);
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.legal {
		display: flex;
		flex: 1 1 100%;
		flex-wrap: wrap;
		column-gap: var(--space-5);
	}

	.tools {
		display: flex;
		flex: 1 1 100%;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		row-gap: var(--space-3);
	}

	.repository {
		--icon-inset: calc((var(--size-control) - var(--size-icon-lg)) / 2);

		display: grid;
		flex: none;
		place-items: center;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		margin-inline-start: calc(-1 * var(--icon-inset));
		border-radius: var(--radius-md);
		color: var(--color-text-muted);
	}

	.repository:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.repository :global(svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.preferences {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-3) var(--space-2);
	}

	@media (width >= 48rem) {
		.inner {
			padding-inline: var(--space-5);
		}

		.legal {
			flex: 0 1 auto;
		}

		.legal + .tools {
			flex: 0 1 auto;
			margin-inline-start: auto;
		}

		.legal + .tools .repository {
			margin-inline-start: 0;
		}
	}

	@media (width >= 64rem) {
		.inner {
			grid-template-columns: minmax(var(--size-footer-intro), 1fr) minmax(0, auto);
		}

		.statement {
			max-inline-size: var(--size-footer-statement);
		}

		.groups {
			grid-template-columns: none;
			grid-auto-columns: minmax(0, var(--size-footer-group-wide));
			grid-auto-flow: column;
			column-gap: var(--space-5);
		}

		.bar {
			grid-column: 1 / -1;
		}
	}
</style>
