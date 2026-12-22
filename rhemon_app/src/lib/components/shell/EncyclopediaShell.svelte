<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/encyclopedia.css';
	import type { Snippet } from 'svelte';
	import { browser } from '$app/env';
	import type { Area } from './area.ts';
	import RestrictionNotice from '#lib/features/restrictions/RestrictionNotice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import EncyclopediaFooter from './EncyclopediaFooter.svelte';
	import EncyclopediaHeader from './EncyclopediaHeader.svelte';
	import { persistNavigationRailOpen, readNavigationRailOpen } from './navigation-rail.ts';
	import SiteNavigation from './SiteNavigation.svelte';

	interface Props {
		area: Area;
		rail: boolean;
		restricted?: boolean;
		children: Snippet;
	}

	let { area, rail, restricted = false, children }: Props = $props();

	const railId = $props.id();

	let railOpen = $state(browser ? readNavigationRailOpen() : true);

	function toggleRail() {
		railOpen = !railOpen;
		persistNavigationRailOpen(railOpen);
	}
</script>

<div class="shell" data-area={area}>
	<a class="skip-link visually-hidden" href="#main-content">{m.shell_skip_to_content()}</a>
	<EncyclopediaHeader
		{area}
		railId={rail ? railId : undefined}
		{railOpen}
		{restricted}
		onToggleRail={toggleRail}
	/>
	<RestrictionNotice />
	<div class={['frame', { 'with-rail': rail && railOpen }]}>
		{#if rail}
			<div id={railId} class="rail" hidden={!railOpen}><SiteNavigation /></div>
		{/if}
		<main id="main-content" tabindex="-1">
			{@render children()}
		</main>
	</div>
	<EncyclopediaFooter />
</div>

<style>
	.shell {
		display: flex;
		flex-direction: column;
		min-block-size: 100dvh;
	}

	.skip-link {
		position: fixed;
		inset-block-start: var(--space-2);
		inset-inline-start: var(--space-2);
		z-index: var(--layer-overlay);
		padding: var(--space-2) var(--space-4);
		background-color: var(--color-text);
		color: var(--color-background);
		text-decoration: none;
	}

	.frame {
		flex: 1;
		inline-size: 100%;
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	main:focus {
		outline: none;
	}

	.rail {
		display: none;
	}

	@media (width >= 48rem) {
		.frame {
			padding-inline: var(--space-5);
		}
	}

	@media (width >= 67rem) {
		.with-rail {
			display: grid;
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
			column-gap: var(--gap-margin-column);
		}

		.with-rail > .rail {
			display: block;
			padding-block: var(--space-5);
		}

		:global(html[data-navigation-rail='hidden']) .with-rail {
			display: block;
		}

		:global(html[data-navigation-rail='hidden']) .with-rail > .rail {
			display: none;
		}
	}
</style>
