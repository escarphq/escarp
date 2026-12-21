<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { m } from '#lib/paraglide/messages.js';
	import { findConsoleSection, type ConsoleSection } from './sections.ts';

	interface Props {
		sections: readonly ConsoleSection[];
	}

	let { sections }: Props = $props();

	const active = $derived(findConsoleSection(page.route.id));
</script>

<nav aria-label={m.console_navigation()}>
	<ul>
		<li>
			<a
				href={resolve('/console')}
				aria-current={page.route.id === '/console' ? 'page' : undefined}
			>
				{m.console_overview()}
			</a>
		</li>
		{#each sections as section (section.route)}
			<li>
				<a
					href={resolve(section.route)}
					aria-current={active !== section
						? undefined
						: page.route.id === section.route
							? 'page'
							: 'true'}
				>
					{section.label()}
				</a>
			</li>
		{/each}
	</ul>
</nav>

<style>
	ul {
		display: flex;
		gap: var(--space-1);
		margin: 0;
		padding: 0;
		overflow-x: auto;
		list-style: none;
	}

	a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control);
		padding-inline: var(--space-3);
		border-radius: var(--radius-md);
		color: var(--color-text-muted);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
		transition:
			background-color var(--duration-fast) var(--easing-standard),
			color var(--duration-fast) var(--easing-standard);
	}

	a:focus-visible {
		outline-offset: calc(-1 * var(--border-width-thick));
	}

	a:hover,
	a[aria-current] {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	@media (width >= 64rem) {
		ul {
			flex-direction: column;
			overflow-x: visible;
		}

		a {
			white-space: normal;
		}

		a[aria-current] {
			box-shadow: inset var(--border-width-thick) 0 0 var(--color-brand-text);
		}
	}

	@media (forced-colors: active) {
		a[aria-current] {
			outline: var(--border-width-thin) solid Highlight;
			outline-offset: calc(-1 * var(--border-width-thick));
		}
	}
</style>
