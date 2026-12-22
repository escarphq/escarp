<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Menu from '@lucide/svelte/icons/menu';
	import Search from '@lucide/svelte/icons/search';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { RouteId } from '$app/types';
	import LanguageMenu from '#lib/components/ui/LanguageMenu.svelte';
	import ThemeMenu from '#lib/components/ui/ThemeMenu.svelte';
	import Wordmark from '#lib/components/ui/Wordmark.svelte';
	import { resolveHelpSearchPath } from '#lib/features/help/links.ts';
	import SearchForm from '#lib/features/search/SearchForm.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getThemePreference } from '#lib/styles/theme-preference.svelte.ts';
	import type { ThemePreference } from '#lib/styles/theme.ts';
	import AccountLinks from './AccountLinks.svelte';
	import type { Area } from './area.ts';
	import IconButton from './IconButton.svelte';
	import NavigationDrawer from './NavigationDrawer.svelte';

	interface Props {
		area: Area;
		railId?: string;
		railOpen?: boolean;
		restricted?: boolean;
		onToggleRail?: () => void;
	}

	const ROUTES_WITH_OWN_SEARCH: ReadonlySet<RouteId | null> = new Set<RouteId>([
		'/',
		'/search',
		'/help/[[lang=help_language]]',
		'/help/[[lang=help_language]]/search'
	]);

	let { area, railId, railOpen = true, restricted = false, onToggleRail }: Props = $props();

	const drawerId = $props.id();
	const theme = getThemePreference();

	let drawerOpen = $state(false);
	let menuButton = $state<HTMLButtonElement>();

	const searchesHelp = $derived(area === 'help');
	const searchAction = $derived(searchesHelp ? resolveHelpSearchPath() : resolve('/search'));
	const searchLabel = $derived(searchesHelp ? m.help_search() : undefined);
	const showsSearch = $derived(
		!restricted && area !== 'account' && !ROUTES_WITH_OWN_SEARCH.has(page.route.id)
	);
	const showsAccount = $derived(!restricted && area !== 'account');

	function selectTheme(preference: ThemePreference) {
		theme.select(preference);
	}
</script>

<header class={['site-header', { restricted }]}>
	<div class="inner">
		<div class="start">
			{#if railId}
				<IconButton
					class="rail-button"
					label={railOpen ? m.navigation_hide() : m.navigation_show()}
					aria-expanded={railOpen}
					aria-controls={railId}
					data-hidden-rail-label={m.navigation_show()}
					onclick={onToggleRail}
				>
					<Menu aria-hidden="true" />
				</IconButton>
			{/if}
			{#if !restricted}
				<span class={['menu', { 'beside-rail': railId }]}>
					<IconButton
						bind:element={menuButton}
						class="menu-button"
						label={m.navigation_open_menu()}
						aria-expanded={drawerOpen}
						aria-controls={drawerId}
						onclick={() => (drawerOpen = !drawerOpen)}
					>
						<Menu aria-hidden="true" />
					</IconButton>
					<NavigationDrawer id={drawerId} trigger={menuButton} bind:open={drawerOpen} />
				</span>
			{/if}
			<a
				class="brand"
				href={resolve('/')}
				aria-label={m.navigation_home()}
				data-sveltekit-preload-data="tap"
			>
				<Wordmark aria-hidden="true" />
			</a>
		</div>
		<div class="search">
			{#if showsSearch}
				<SearchForm
					action={searchAction}
					label={searchLabel}
					landmarkLabel={searchLabel ?? m.navigation_global_search()}
				/>
			{/if}
		</div>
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
			<div class="preferences">
				<LanguageMenu placement="below" />
				<ThemeMenu value={theme.current} onchange={selectTheme} />
			</div>
			{#if showsAccount}
				<div class="account"><AccountLinks /></div>
			{/if}
		</div>
	</div>
</header>

<style>
	.site-header {
		--header-icon-inset: calc((var(--size-control) - var(--size-icon-lg)) / 2);

		position: relative;
		z-index: var(--layer-header);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
	}

	.inner {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		column-gap: var(--space-3);
		max-inline-size: var(--width-content);
		block-size: var(--size-header);
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	.start {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-inline-size: 0;
		margin-inline-start: calc(-1 * var(--header-icon-inset));
	}

	.menu {
		position: relative;
		display: flex;
	}

	.brand {
		display: flex;
		min-inline-size: 0;
		color: var(--color-text);
		font-size: 2rem;
	}

	.start :global(.icon-button),
	.search-link {
		color: var(--color-text);
	}

	.start :global(.icon-button svg),
	.search-link :global(svg) {
		inline-size: var(--size-icon-lg);
		block-size: var(--size-icon-lg);
	}

	.start :global(.icon-button:hover),
	.search-link:hover {
		border-color: transparent;
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.start :global(.menu-button[aria-expanded='true']) {
		background-color: var(--color-surface-muted);
	}

	.site-header :global(.rail-button) {
		display: none;
	}

	.search {
		display: none;
	}

	.end {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		margin-inline-end: calc(-1 * var(--header-icon-inset));
	}

	.preferences,
	.account {
		display: none;
	}

	.restricted .preferences {
		display: flex;
		align-items: center;
		gap: var(--space-1);
	}

	.search-link {
		display: grid;
		place-items: center;
		inline-size: var(--size-control);
		block-size: var(--size-control);
		border-radius: var(--radius-md);
		transition: background-color var(--duration-fast) var(--easing-standard);
	}

	@media (width >= 48rem) {
		.inner {
			grid-template-columns:
				auto minmax(0, 1fr)
				minmax(calc(var(--size-header-preferences) + var(--size-header-account)), auto);
			column-gap: var(--space-5);
			padding-inline: var(--space-5);
		}

		.search {
			display: block;
			max-inline-size: var(--size-header-search);
		}

		.search-link {
			display: none;
		}

		.end {
			gap: var(--space-2);
			margin-inline-end: 0;
		}

		.preferences {
			display: flex;
			align-items: center;
			gap: var(--space-1);
		}

		.preferences:last-child {
			margin-inline-end: calc((var(--size-icon) - var(--size-control)) / 2);
		}

		.preferences :global(.theme-menu .trigger:is(:hover, [aria-expanded='true'])) {
			background-color: var(--color-surface-muted);
		}

		.account {
			--chrome-end-overhang: calc(-1 * (var(--space-2) + var(--border-width-thin)));

			display: flex;
			justify-content: flex-end;
		}
	}

	@media (48rem <= width < 67rem) {
		.preferences :global(.language-menu :is(.current, .chevron)) {
			display: none;
		}

		.preferences :global(.language-menu .trigger:is(:hover, [aria-expanded='true'])) {
			background-color: var(--color-surface-muted);
		}
	}

	@media (width < 67rem) {
		.restricted .preferences :global(.language-menu :is(.current, .chevron)) {
			display: none;
		}
	}

	@media (width >= 67rem) {
		.inner {
			--size-header-preferences: var(--size-header-preferences-wide);

			grid-template-columns:
				var(--size-margin-column) minmax(0, 1fr)
				minmax(calc(var(--size-header-preferences) + var(--size-header-account)), auto);
			column-gap: var(--gap-margin-column);
		}

		.site-header :global(.rail-button) {
			display: inline-grid;
		}

		.beside-rail {
			display: none;
		}
	}
</style>
