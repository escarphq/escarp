<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		unreadOnly: boolean;
	}

	let { unreadOnly }: Props = $props();
</script>

<nav
	aria-label={m.notifications_filter_label()}
	data-sveltekit-keepfocus
	data-sveltekit-noscroll
	data-sveltekit-replacestate
>
	<ul>
		<li>
			<a href={resolve('/notifications')} aria-current={unreadOnly ? undefined : 'page'}>
				{m.notifications_filter_all()}
			</a>
		</li>
		<li>
			<a
				href={resolve('/notifications?unread=true')}
				aria-current={unreadOnly ? 'page' : undefined}
			>
				{m.notifications_unread()}
			</a>
		</li>
	</ul>
</nav>

<style>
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

	@media (forced-colors: active) {
		a[aria-current='page'] {
			border-block-end: var(--border-width-thick) solid Highlight;
		}
	}
</style>
