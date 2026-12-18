<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/fonts.css';
	import '#lib/styles/tokens.css';
	import '#lib/styles/base.css';
	import { page } from '$app/state';
	import favicon from '#lib/assets/favicon.svg';
	import AppShell from '#lib/components/shell/AppShell.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const STUDIO_ROUTE_PREFIX = '/studio/';

	const fullscreen = $derived(
		page.error === null && (page.route.id?.startsWith(STUDIO_ROUTE_PREFIX) ?? false)
	);
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

{#if fullscreen}
	{@render children()}
{:else}
	<AppShell>
		{@render children()}
	</AppShell>
{/if}
