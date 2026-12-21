<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import LifeBuoy from '@lucide/svelte/icons/life-buoy';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { resolveHelpHomePath } from '#lib/features/help/links.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { isNavigationItemActive, NAVIGATION_ITEMS } from './navigation.ts';

	interface Props {
		layout?: 'bar' | 'list';
		condensed?: boolean;
	}

	let { layout = 'bar', condensed = false }: Props = $props();

	const items = $derived(
		condensed ? NAVIGATION_ITEMS.filter(({ besideSearch }) => besideSearch) : NAVIGATION_ITEMS
	);
	const helpPath = $derived(resolveHelpHomePath());
	const helpActive = $derived(
		isNavigationItemActive(new URL(helpPath, page.url.href).pathname, page.url.pathname)
	);
</script>

<ul class={['navigation-list', layout, { condensed }]}>
	{#each items as item (item.href)}
		{@const href = resolve(item.href)}
		{@const active = isNavigationItemActive(href, page.url.pathname)}
		<li>
			<a
				{href}
				class={{ active }}
				title={condensed ? item.label() : undefined}
				aria-current={active ? 'page' : undefined}
				data-sveltekit-preload-data={item.preloadData}
			>
				<item.icon class="navigation-icon" aria-hidden="true" />
				<span class="label">{item.label()}</span>
			</a>
		</li>
	{/each}
	{#if layout === 'list'}
		<li>
			<a
				href={helpPath}
				class={{ active: helpActive }}
				aria-current={helpActive ? 'page' : undefined}
			>
				<LifeBuoy class="navigation-icon" aria-hidden="true" />
				<span class="label">{m.footer_help()}</span>
			</a>
		</li>
	{/if}
</ul>

<style>
	.navigation-list {
		display: flex;
		padding: 0;
		list-style: none;
	}

	.list {
		flex-direction: column;
		gap: var(--space-1);
	}

	a {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-block-size: var(--size-control);
		padding-inline: calc(var(--space-3) - var(--border-width-thin));
		border: var(--border-width-thin) solid transparent;
		border-radius: var(--radius-md);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			border-color var(--duration-fast) var(--easing-standard);
	}

	a:hover,
	a.active {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	a:hover {
		border-color: var(--color-border);
	}

	a :global(.navigation-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-text-muted);
	}

	a.active :global(.navigation-icon) {
		color: var(--color-brand-text);
	}

	.list a {
		gap: var(--space-3);
		min-block-size: var(--size-control-lg);
		font-size: var(--font-size-md);
		white-space: normal;
	}

	@media (forced-colors: active) {
		a.active {
			border-color: Highlight;
		}
	}

	@media (48rem <= width < 64rem) {
		.condensed .label {
			position: absolute;
			inline-size: 1px;
			block-size: 1px;
			overflow: hidden;
			clip-path: inset(50%);
		}

		.condensed a {
			justify-content: center;
			inline-size: var(--size-control);
			padding-inline: 0;
		}
	}
</style>
