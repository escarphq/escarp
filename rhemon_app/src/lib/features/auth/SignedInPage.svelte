<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getAccountSession } from './account-session.svelte.ts';
	import { resolveSignInPath } from './return-path.ts';

	interface Props {
		title: string;
		lead: string;
		signedOutTitle: string;
		children: Snippet;
	}

	let { title, lead, signedOutTitle, children }: Props = $props();

	const session = getAccountSession();
</script>

<svelte:head>
	<meta name="robots" content="noindex" />
</svelte:head>

<PageLayout {title}>
	<div class="signed-in-page">
		<header>
			<h1>{title}</h1>
			<p>{lead}</p>
		</header>
		{#if session.status === 'signed-in'}
			{@render children()}
		{:else if session.status === 'signed-out'}
			<Notice title={signedOutTitle}>
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
				<a href={resolveSignInPath(`${page.url.pathname}${page.url.search}`)}>
					{m.account_sign_in()}
				</a>
			</Notice>
		{:else}
			<p class="loading" role="status">{m.settings_checking_session()}</p>
		{/if}
	</div>
</PageLayout>

<style>
	.signed-in-page {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	.signed-in-page > :global(*) {
		min-inline-size: 0;
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h1 {
		font-size: var(--font-size-title);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
		overflow-wrap: anywhere;
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}

	header p,
	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}
</style>
