<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { m } from '#lib/paraglide/messages.js';
	import { SETTINGS_SECTIONS } from './sections.ts';
</script>

<nav class="settings-navigation" aria-label={m.settings_title()}>
	<ul>
		{#each SETTINGS_SECTIONS as section (section.route)}
			<li>
				<a
					href={resolve(section.route)}
					aria-current={page.route.id === section.route ? 'page' : undefined}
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
		scrollbar-width: none;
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

	a:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	a[aria-current='page'] {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	@media (width >= 48rem) {
		ul {
			flex-direction: column;
			overflow-x: visible;
		}

		a[aria-current='page'] {
			box-shadow: inset var(--border-width-thick) 0 0 var(--color-brand-text);
		}
	}
</style>
