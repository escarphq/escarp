<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import TabBar from '#lib/components/encyclopedia/TabBar.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		unreadOnly: boolean;
		tools?: Snippet;
	}

	let { unreadOnly, tools }: Props = $props();

	const tabs = $derived([
		{
			id: 'all',
			label: m.notifications_filter_all(),
			href: resolve('/notifications'),
			current: !unreadOnly
		},
		{
			id: 'unread',
			label: m.notifications_unread(),
			href: resolve('/notifications?unread=true'),
			current: unreadOnly
		}
	]);
</script>

<div class="filter" data-sveltekit-keepfocus data-sveltekit-noscroll data-sveltekit-replacestate>
	<TabBar label={m.notifications_filter_label()} {tabs} {tools} />
</div>

<style>
	.filter {
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}
</style>
