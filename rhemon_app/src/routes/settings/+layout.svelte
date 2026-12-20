<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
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

<PageLayout {title}>
	<div class="settings">
		<header class="settings-header">
			<h1>{m.settings_title()}</h1>
		</header>
		<SettingsNavigation />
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
	</div>
</PageLayout>

<style>
	.settings {
		display: grid;
		gap: var(--space-5);
	}

	.settings > :global(*) {
		min-inline-size: 0;
	}

	.settings-header {
		padding-block-end: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h1 {
		font-size: var(--font-size-3xl);
		letter-spacing: var(--letter-spacing-tight);
		overflow-wrap: anywhere;
	}

	.settings-content {
		min-inline-size: 0;
		max-inline-size: var(--size-settings-content);
	}

	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width >= 48rem) {
		.settings {
			grid-template-columns: var(--size-settings-navigation) minmax(0, 1fr);
			column-gap: var(--space-7);
		}

		.settings-header {
			grid-column: 1 / -1;
		}
	}
</style>
