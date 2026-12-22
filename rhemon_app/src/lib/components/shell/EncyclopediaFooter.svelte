<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		listFooterGroups,
		listLegalLinks,
		REPOSITORY_URL,
		resolveContentLicensingPath,
		type FooterLink
	} from './footer-links.ts';
	import GitHubMark from './GitHubMark.svelte';

	const LINKS_PER_COLUMN = 3;

	const id = $props.id();
	const groups = listFooterGroups();
	const legalLinks = listLegalLinks();
</script>

{#snippet links(entries: readonly FooterLink[])}
	{#each entries as link (link.href)}
		<li>
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={link.href} rel={link.external ? 'external' : undefined}>{link.label()}</a>
		</li>
	{/each}
{/snippet}

<footer class="site-footer">
	<div class="inner">
		<div class="identity">
			<a
				class="brand"
				href={resolve('/')}
				aria-label={m.navigation_home()}
				data-sveltekit-preload-data="tap"
			>
				<Wordmark aria-hidden="true" />
			</a>
			<p>{m.footer_description()}</p>
		</div>
		<nav class="groups" aria-label={m.footer_navigation()}>
			{#each groups as { title, links: entries }, index (title)}
				<div class="group" style:--link-columns={Math.ceil(entries.length / LINKS_PER_COLUMN)}>
					<h2 id="{id}-{index}">{title()}</h2>
					<ul aria-labelledby="{id}-{index}">{@render links(entries)}</ul>
				</div>
			{/each}
		</nav>
		<div class="imprint">
			<div class="licensing">
				<p>
					{m.footer_license_notice()}
					<a class="licensing-link" href={resolveContentLicensingPath()}>{m.footer_licensing()}</a>
				</p>
				{#if legalLinks.length > 0}
					<ul class="legal">{@render links(legalLinks)}</ul>
				{/if}
			</div>
			<a
				class="repository"
				href={REPOSITORY_URL}
				rel="external"
				aria-label={m.footer_github()}
				title={m.footer_github()}
			>
				<GitHubMark />
			</a>
		</div>
	</div>
</footer>

<style>
	.site-footer {
		border-block-start: var(--border-width-thin) solid var(--color-rule);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.inner {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5) var(--gap-margin-column);
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-5) var(--space-4) var(--space-4);
	}

	.identity {
		display: grid;
		align-content: start;
		gap: var(--space-1);
		min-inline-size: 0;
		line-height: var(--line-height-snug);
	}

	.brand {
		display: flex;
		justify-self: start;
		margin-block-end: var(--space-1);
		color: var(--color-text);
		font-size: 1.5rem;
	}

	.groups {
		--group-gap: var(--space-5);

		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4) var(--group-gap);
		min-inline-size: 0;
	}

	.group {
		flex: 0 1
			calc(
				var(--link-columns) * var(--size-footer-column) + (var(--link-columns) - 1) * var(--space-5)
			);
		min-inline-size: 0;
	}

	h2 {
		margin-block-end: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-regular);
		line-height: var(--line-height-normal);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	.group ul {
		columns: var(--link-columns) var(--size-footer-column);
		column-gap: var(--space-5);
	}

	.group li {
		break-inside: avoid;
	}

	a {
		display: inline-block;
		padding-block: var(--space-1);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-snug);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.imprint {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2) var(--gap-margin-column);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		line-height: var(--line-height-normal);
	}

	.licensing {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	.licensing p {
		max-inline-size: var(--measure-reading);
		text-wrap: pretty;
	}

	.licensing-link {
		display: inline-block;
		padding: 0;
		color: var(--color-accent);
		font-size: inherit;
		line-height: inherit;
		text-decoration: underline;
	}

	.licensing-link:hover {
		color: var(--color-accent-hover);
	}

	.legal {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-5);
	}

	.legal a {
		color: inherit;
		font-size: inherit;
	}

	.legal a:hover {
		color: var(--color-text);
	}

	.repository {
		--repository-inset: calc((var(--size-icon-lg) - var(--size-control)) / 2);

		display: grid;
		place-items: center;
		justify-self: start;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		margin-inline-start: var(--repository-inset);
		padding: 0;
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

	@media (width >= 48rem) {
		.inner {
			--size-footer-column: var(--size-footer-column-wide);

			padding-inline: var(--space-5);
		}

		.groups {
			--group-gap: var(--space-7);
		}

		.imprint {
			grid-template-columns: minmax(0, 1fr) auto;
			align-items: start;
		}

		.repository {
			justify-self: end;
			margin-block-start: calc((var(--line-height-normal) * 1em - var(--size-control)) / 2);
			margin-inline: 0;
		}
	}

	@media (width >= 67rem) {
		.inner {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
		}

		.imprint {
			grid-column: 1 / -1;
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr) auto;
		}

		.licensing {
			grid-column: 2;
		}
	}
</style>
