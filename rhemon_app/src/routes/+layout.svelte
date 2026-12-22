<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/styles/fonts.css';
	import '#lib/styles/tokens.css';
	import '#lib/styles/base.css';
	import { onMount } from 'svelte';
	import { afterNavigate, onNavigate } from '$app/navigation';
	import { page } from '$app/state';
	import faviconPng from '#lib/assets/favicon-32.png';
	import favicon from '#lib/assets/favicon.svg';
	import AppShell from '#lib/components/shell/AppShell.svelte';
	import { resolveArea, showsNavigationRail, usesSiteShell } from '#lib/components/shell/area.ts';
	import EditorFrame from '#lib/components/shell/EditorFrame.svelte';
	import EncyclopediaShell from '#lib/components/shell/EncyclopediaShell.svelte';
	import { AccountSession, setAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { ConsoleAccess, setConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { isPrivate } from '#lib/features/instance-access/instance.ts';
	import {
		setUnreadNotifications,
		UnreadNotifications
	} from '#lib/features/notifications/unread-notifications.svelte.ts';
	import { loadPageInOtherLocale, reloadRestoredPage } from '#lib/i18n/locale-navigation.ts';
	import { ThemePreferenceState, setThemePreference } from '#lib/styles/theme-preference.svelte.ts';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	const UNKNOWN_ACCESS = 'unknown';

	const accountSession = setAccountSession(new AccountSession());
	setConsoleAccess(new ConsoleAccess());
	const unreadNotifications = setUnreadNotifications(new UnreadNotifications());
	const themePreference = setThemePreference(new ThemePreferenceState());

	onNavigate(loadPageInOtherLocale);
	afterNavigate(() => unreadNotifications.refreshAfterNavigation());

	const restricted = $derived(isPrivate(data.instance) && data.admission !== 'admitted');

	$effect(() =>
		unreadNotifications.follow(restricted ? null : (accountSession.account?.id ?? null))
	);

	$effect(() => {
		document.documentElement.dataset.instanceAccess = data.instance?.access ?? UNKNOWN_ACCESS;
	});

	onMount(() => {
		themePreference.load();
		void accountSession.refresh();
	});

	const area = $derived(resolveArea(page.route.id, page.error !== null, page.url.pathname));
</script>

<svelte:window onpageshow={reloadRestoredPage} />

<svelte:head>
	<link rel="icon" href={faviconPng} sizes="32x32" type="image/png" />
	<link rel="icon" href={favicon} type="image/svg+xml" />
</svelte:head>

{#if area === 'studio'}
	{@render children()}
{:else if area === 'editor'}
	<EditorFrame>{@render children()}</EditorFrame>
{:else if usesSiteShell(area)}
	<EncyclopediaShell
		{area}
		{restricted}
		rail={!restricted && showsNavigationRail(page.route.id, page.error !== null, area)}
	>
		{@render children()}
	</EncyclopediaShell>
{:else}
	<AppShell>{@render children()}</AppShell>
{/if}
