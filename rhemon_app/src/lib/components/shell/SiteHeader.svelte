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
	<div class="inner">
		{#if !isHome}
			<a class="brand" href={resolve('/')} aria-label={m.navigation_home()}>
				<Wordmark aria-hidden="true" />
			</a>
		{/if}
		<nav class="primary-navigation" aria-label={m.navigation_main()}>
			<NavigationList />
		</nav>
		<div class="tools">
			{#if showsSearch}
				<div class="search">
					<SearchForm
						variant="compact"
						action={searchAction}
						label={searchLabel}
						landmarkLabel={searchLabel ?? m.navigation_global_search()}
					/>
				</div>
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
		gap: var(--space-6);
		max-inline-size: var(--width-content);
		block-size: var(--size-header);
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	.brand {
		display: flex;
		flex: none;
		color: var(--color-text);
		font-size: var(--font-size-3xl);
	}

	.primary-navigation,
	.account,
	.search {
		display: none;
	}

	.tools {
		display: flex;
		align-items: center;
		gap: var(--space-4);
		flex: 1;
		justify-content: flex-end;
		min-inline-size: 0;
	}

	.search {
		flex: 1;
		max-inline-size: var(--size-header-search);
	}

	.search-link {
		display: grid;
		place-items: center;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		border-radius: var(--radius-md);
		color: var(--color-text);
	}

	.search-link:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.search-link :global(svg) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	.tools :global(.menu-button) {
		color: var(--color-text);
	}

	@media (width >= 48rem) {
		.inner {
			padding-inline: var(--space-5);
		}

		.primary-navigation,
		.account {
			display: block;
		}

		.tools :global(.menu-button) {
			display: none;
		}
	}

	@media (width >= 64rem) {
		.search {
			display: block;
		}

		.search-link {
			display: none;
		}
	}
</style>
