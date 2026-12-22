<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { findSettingsSection } from '#lib/features/account-settings/sections.ts';
	import SettingsNavigation from '#lib/features/account-settings/SettingsNavigation.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const session = getAccountSession();
	const section = $derived(findSettingsSection(page.route.id));
	const title = $derived(
		section ? m.settings_section_title({ section: section.label() }) : m.settings_title()
	);
</script>

<PageFrame {title}>
	{#snippet heading()}
		<PageHeading title={m.settings_title()} />
	{/snippet}
	{#snippet margin()}
		<SettingsNavigation />
	{/snippet}
	<div class="settings-content">
		{#if session.status === 'signed-in'}
			{@render children()}
		{:else if session.status === 'signed-out'}
			<Notice title={m.settings_signed_out_title()}>
				{m.settings_signed_out_text()}
				<a href={resolve('/login')}>{m.account_sign_in()}</a>
			</Notice>
		{:else}
			<p class="loading" role="status">{m.settings_checking_session()}</p>
		{/if}
	</div>
</PageFrame>

<style>
	.settings-content {
		max-inline-size: var(--measure-reading);
	}

	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
