<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/fonts.css';
	import '#lib/styles/tokens.css';
	import '#lib/styles/base.css';
	import { onMount } from 'svelte';
	import favicon from '#lib/assets/favicon.svg';
	import AppShell from '#lib/components/shell/AppShell.svelte';
	import { AccountSession, setAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const accountSession = setAccountSession(new AccountSession());

	onMount(() => {
		void accountSession.refresh();
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<AppShell>
	{@render children()}
</AppShell>
