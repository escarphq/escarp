<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
	import PageHeading from '#lib/components/encyclopedia/PageHeading.svelte';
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

<PageFrame {title}>
	<div class="signed-in-page">
		<PageHeading {title} {lead} />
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
</PageFrame>

<style>
	.signed-in-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.loading {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
