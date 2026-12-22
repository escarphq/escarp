<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { page } from '$app/state';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getUnreadNotifications } from '#lib/features/notifications/unread-notifications.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { listSiteNavigation } from './site-navigation.ts';

	const id = $props.id();
	const session = getAccountSession();
	const unread = getUnreadNotifications();

	const groups = $derived(
		listSiteNavigation({
			editing: RHEMON_STUDIO_ENABLED,
			signedIn: session.status === 'signed-in',
			watching: session.status === 'signed-in' && unread.available
		})
	);
</script>

<nav class="site-navigation" aria-label={m.navigation_main()}>
	{#each groups as group (group.id)}
		<div class="group">
			<h2 id="{id}-{group.id}">{group.title}</h2>
			<ul aria-labelledby="{id}-{group.id}">
				{#each group.items as item (item.href)}
					<li>
						<!-- eslint-disable svelte/no-navigation-without-resolve -->
						<a
							href={item.href}
							aria-current={new URL(item.href, page.url.href).pathname === page.url.pathname
								? 'page'
								: undefined}
							data-sveltekit-preload-data={item.preloadData}
						>
							{item.label}
						</a>
						<!-- eslint-enable svelte/no-navigation-without-resolve -->
					</li>
				{/each}
			</ul>
		</div>
	{/each}
</nav>

<style>
	.site-navigation {
		display: grid;
		align-content: start;
		gap: var(--space-4);
		font-size: var(--font-size-sm);
	}

	.group + .group {
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		margin-block-end: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-regular);
		line-height: var(--line-height-normal);
	}

	ul {
		padding: 0;
		list-style: none;
	}

	a {
		position: relative;
		display: flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		color: var(--color-text);
		line-height: var(--line-height-snug);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	a[aria-current='page'] {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		text-decoration: none;
	}

	a[aria-current='page']::before {
		position: absolute;
		inset-block: var(--space-1);
		inset-inline-start: calc(-1 * var(--space-3));
		inline-size: var(--size-place-marker, var(--border-width-thick));
		border-radius: var(--radius-sm);
		background-color: var(--color-place);
		content: '';
	}

	@media (forced-colors: active) {
		a[aria-current='page']::before {
			background-color: Highlight;
		}
	}
</style>
