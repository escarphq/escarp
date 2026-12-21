<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';

	type ProfileSection = 'profile' | 'contributions';

	interface Props {
		username: string;
		active: ProfileSection;
	}

	let { username, active }: Props = $props();

	const sections = $derived([
		{ id: 'profile', label: m.profile_tab_profile(), href: resolve('/@[username]', { username }) },
		{
			id: 'contributions',
			label: m.changes_contributions_tab(),
			href: resolve('/@[username]/contributions', { username })
		}
	] satisfies { id: ProfileSection; label: string; href: string }[]);
</script>

<nav class="profile-tabs" aria-label={m.profile_sections()}>
	<ul>
		{#each sections as section (section.id)}
			<li>
				<a href={section.href} aria-current={section.id === active ? 'page' : undefined}>
					{section.label}
				</a>
			</li>
		{/each}
	</ul>
</nav>

<style>
	.profile-tabs {
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	ul {
		display: flex;
		gap: var(--space-5);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 transparent;
		transition:
			color var(--duration-fast) var(--easing-standard),
			box-shadow var(--duration-fast) var(--easing-standard);
	}

	a:hover {
		color: var(--color-text);
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 var(--color-border);
	}

	a[aria-current='page'] {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 var(--color-accent);
	}
</style>
