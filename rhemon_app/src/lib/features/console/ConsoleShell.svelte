<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import { describeSettingsFailure } from '#lib/features/account-settings/failures.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from './console-access.svelte.ts';
	import ConsoleNavigation from './ConsoleNavigation.svelte';
	import { findConsoleSection, isSectionAvailable } from './sections.ts';

	interface Props {
		children: Snippet;
	}

	let { children }: Props = $props();

	const session = getAccountSession();
	const access = getConsoleAccess();

	const accountId = $derived(session.status === 'signed-in' ? session.account?.id : undefined);
	const section = $derived(findConsoleSection(page.route.id));
	const allowed = $derived(
		section ? isSectionAvailable(section, access.permissions) : access.sections.length > 0
	);
	const title = $derived(
		section ? m.console_section_title({ section: section.label() }) : m.console_title()
	);

	$effect(() => {
		if (accountId !== undefined) void access.load(accountId);
	});
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout {title}>
	<div class="console">
		<header class="console-header">
			<h1>{m.console_title()}</h1>
		</header>
		{#if session.status === 'signed-out'}
			<div class="console-content">
				<Notice title={m.console_signed_out_title()}>
					{m.console_signed_out_text()}
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a href={resolveSignInPath(`${page.url.pathname}${page.url.search}`)}>
						{m.account_sign_in()}
					</a>
				</Notice>
			</div>
		{:else if access.status === 'failed' && access.failure && accountId !== undefined}
			<div class="console-content">
				<LoadFailure
					title={m.console_access_failed()}
					message={describeSettingsFailure(access.failure)}
					onretry={() => void access.load(accountId)}
				/>
			</div>
		{:else if access.status !== 'ready' && access.permissions.size === 0}
			<p class="console-content loading" role="status">{m.console_access_loading()}</p>
		{:else}
			{#if access.sections.length > 0}
				<ConsoleNavigation sections={access.sections} />
			{/if}
			<div class="console-content">
				{#if allowed}
					{@render children()}
				{:else}
					<Notice title={m.console_denied_title()}>{m.console_denied_text()}</Notice>
				{/if}
			</div>
		{/if}
	</div>
</PageLayout>

<style>
	.console {
		display: grid;
		gap: var(--space-5);
	}

	.console > :global(*) {
		min-inline-size: 0;
	}

	.console-header {
		padding-block-end: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h1 {
		font-size: var(--font-size-3xl);
		letter-spacing: var(--letter-spacing-tight);
		overflow-wrap: anywhere;
	}

	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width >= 64rem) {
		.console {
			grid-template-columns: var(--size-settings-navigation) minmax(0, 1fr);
			column-gap: var(--space-7);
		}

		.console-header {
			grid-column: 1 / -1;
		}

		.console-content {
			grid-column: 2;
		}
	}
</style>
