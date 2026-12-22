<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { isReachableWithoutAdmission } from '#lib/features/instance-access/gate.ts';
	import { isPrivate } from '#lib/features/instance-access/instance.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { findSettingsSection, SETTINGS_SECTIONS } from './sections.ts';

	const sections = $derived(
		isPrivate(page.data.instance) && page.data.admission === 'waiting'
			? SETTINGS_SECTIONS.filter(({ route }) => isReachableWithoutAdmission(route, 'waiting'))
			: SETTINGS_SECTIONS
	);
	const current = $derived(findSettingsSection(page.route.id));
</script>

<nav class="settings-navigation" aria-label={m.settings_title()}>
	<ul>
		{#each sections as section (section.route)}
			<li>
				<a
					href={resolve(section.route)}
					aria-current={current === section
						? page.route.id === section.route
							? 'page'
							: 'true'
						: undefined}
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
		flex-wrap: wrap;
		column-gap: var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--font-size-sm);
	}

	a {
		display: flex;
		align-items: center;
		min-block-size: var(--size-control);
		border-block-start: var(--size-place-marker, var(--border-width-thick)) solid transparent;
		color: var(--color-text-muted);
		line-height: var(--line-height-snug);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	a[aria-current] {
		border-block-start-color: var(--color-place);
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		text-decoration: none;
	}

	@media (width >= 67rem) {
		ul {
			display: grid;
			padding-block-start: var(--space-2);
			border-block-start: var(--border-width-thin) solid var(--color-rule);
		}

		a {
			position: relative;
			min-block-size: var(--size-control-sm);
			border-block-start: none;
			color: var(--color-text);
		}

		a[aria-current]::before {
			position: absolute;
			inset-block: var(--space-1);
			inset-inline-start: calc(-1 * var(--space-3));
			inline-size: var(--size-place-marker, var(--border-width-thick));
			background-color: var(--color-place);
			content: '';
		}
	}

	@media (forced-colors: active) {
		a[aria-current] {
			border-block-start-color: Highlight;
		}

		a[aria-current]::before {
			background-color: Highlight;
		}
	}
</style>
