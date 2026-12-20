<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Menu, Search } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import type { RouteId } from '$app/types';
	import { page } from '$app/state';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { resolveHelpHomePath, resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import AccountLinks from './AccountLinks.svelte';
	import IconButton from './IconButton.svelte';
	import MobileNavigation from './MobileNavigation.svelte';
	import NavigationList from './NavigationList.svelte';
	import { isNavigationItemActive } from './navigation.ts';

	const ROUTES_WITH_OWN_SEARCH: ReadonlySet<RouteId | null> = new Set<RouteId>([
		'/',
		'/search',
		'/help/[[lang=help_language]]',
		'/help/[[lang=help_language]]/search'
	]);

	const drawerId = $props.id();

	let drawerOpen = $state(false);

	const isHome = $derived(page.route.id === '/');
	const helpPathname = $derived(new URL(resolveHelpHomePath(), page.url.href).pathname);
	const isHelp = $derived(isNavigationItemActive(helpPathname, page.url.pathname));
	const searchAction = $derived(isHelp ? resolveHelpSearchPath() : resolve('/search'));
	const searchLabel = $derived(isHelp ? m.help_search() : undefined);
	const showsSearch = $derived(!ROUTES_WITH_OWN_SEARCH.has(page.route.id));
</script>

<header class="site-header">
	<div class={['inner', { searchable: showsSearch }]}>
		<div class="start">
			{#if !isHome}
				<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
					<Wordmark aria-hidden="true" />
				</a>
			{/if}
			<nav class="primary-navigation" aria-label={m.navigation_main()}>
				<NavigationList condensed={showsSearch} />
			</nav>
		</div>
		{#if showsSearch}
			<div class="search">
				<SearchForm
					variant="compact"
					action={searchAction}
					label={searchLabel}
					landmarkLabel={searchLabel ?? m.navigation_global_search()}
				/>
			</div>
		{/if}
		<div class="end">
			{#if showsSearch}
				<a
					class="search-link"
					href={searchAction}
					aria-label={searchLabel ?? m.navigation_search()}
				>
					<Search aria-hidden="true" />
				</a>
			{/if}
			<div class="account">
				<AccountLinks />
			</div>
			<IconButton
				class="menu-button"
				label={m.navigation_open_menu()}
				aria-expanded={drawerOpen}
				aria-controls={drawerId}
				onclick={() => (drawerOpen = true)}
			>
				<Menu aria-hidden="true" />
			</IconButton>
		</div>
	</div>
	<MobileNavigation id={drawerId} bind:open={drawerOpen} />
</header>

<style>
	.site-header {
		position: relative;
		z-index: var(--layer-header);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
	}

	.inner {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-4);
		max-inline-size: var(--width-content);
		block-size: var(--size-header);
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	.start,
	.end {
		display: flex;
		align-items: center;
	}

	.start {
		gap: var(--space-4);
		min-inline-size: 0;
	}

	.end {
		--control-inline-size: min(var(--size-control), 15vw);

		flex: 1 0 auto;
		justify-content: flex-end;
		gap: var(--space-1);
		margin-inline-end: calc((var(--size-icon) - var(--control-inline-size)) / 2);
	}

	.brand {
		display: flex;
		min-inline-size: 0;
		color: var(--color-text);
		font-size: var(--font-size-3xl);
	}

	.primary-navigation,
	.account,
	.search {
		display: none;
	}

	.search-link {
		display: grid;
		place-items: center;
		flex: none;
		inline-size: var(--control-inline-size);
		block-size: var(--size-control);
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		color: var(--color-text);
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	.search-link:hover {
		border-color: var(--color-border);
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.search-link :global(svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.end :global(.menu-button) {
		inline-size: var(--control-inline-size);
		color: var(--color-text);
	}

	.end :global(.menu-button svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	@media (width >= 48rem) {
		.inner {
			padding-inline: var(--space-5);
		}

		.start:not(:has(.brand)) {
			margin-inline-start: calc(-1 * var(--space-3));
		}

		.end {
			flex: none;
			margin-inline-end: 0;
		}

		.primary-navigation,
		.account,
		.search {
			display: block;
		}

		.searchable {
			display: grid;
			grid-template-columns: max-content minmax(0, 1fr) minmax(
					var(--size-header-account),
					max-content
				);
		}

		.search-link,
		.end :global(.menu-button) {
			display: none;
		}
	}

	@media (width >= 64rem) {
		.searchable {
			grid-template-columns:
				minmax(max-content, 1fr)
				minmax(
					0,
					min(var(--size-header-search), 100% - 2 * (var(--size-header-side) + var(--space-4)))
				)
				minmax(max-content, 1fr);
		}
	}
</style>
