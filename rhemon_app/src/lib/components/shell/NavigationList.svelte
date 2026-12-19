<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { isNavigationItemActive, NAVIGATION_ITEMS } from './navigation.ts';

	interface Props {
		layout?: 'bar' | 'list';
	}

	let { layout = 'bar' }: Props = $props();
</script>

<ul class={['navigation-list', layout]}>
	{#each NAVIGATION_ITEMS as item (item.href)}
		{@const href = resolve(item.href)}
		{@const active = isNavigationItemActive(href, page.url.pathname)}
		<li>
			<a
				{href}
				class={{ active }}
				aria-current={active ? 'page' : undefined}
				data-sveltekit-preload-data={item.preloadData}
			>
				{item.label()}
			</a>
		</li>
	{/each}
</ul>

<style>
	.navigation-list {
		display: flex;
		padding: 0;
		list-style: none;
	}

	.bar {
		gap: var(--space-5);
	}

	.list {
		flex-direction: column;
	}

	a {
		display: flex;
		align-items: center;
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		text-underline-offset: 0.35em;
	}

	a:hover {
		color: var(--color-text);
		text-decoration: underline;
		text-decoration-thickness: var(--border-width-thin);
	}

	a.active {
		text-decoration: underline;
		text-decoration-color: var(--color-brand-text);
		text-decoration-thickness: var(--border-width-thick);
	}

	.bar a {
		font-size: var(--font-size-sm);
	}

	.list a {
		min-block-size: var(--size-control);
		font-size: var(--font-size-lg);
	}
</style>
