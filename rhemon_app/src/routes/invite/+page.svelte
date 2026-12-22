<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { afterNavigate, replaceState } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import { resolveHelpEntryPath } from '#lib/features/help/links.ts';
	import { readInvitationFragment } from '#lib/features/instance-access/invitation-link.ts';
	import InvitationSignUp from '#lib/features/instance-access/InvitationSignUp.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const session = getAccountSession();

	let linkedCode = $state<string>();
	let linkReads = $state(0);

	const closed = $derived(data.instance?.registration === 'closed');

	afterNavigate(() => {
		if (linkReads === 0) captureInvitationLink();
	});

	function captureInvitationLink() {
		linkedCode = readInvitationFragment(location.hash);
		if (location.hash) void replaceState(resolve('/invite'), page.state);
		linkReads += 1;
	}

	function captureInvitationLinkFromHashChange() {
		if (readInvitationFragment(location.hash)) captureInvitationLink();
	}
</script>

<svelte:window onhashchange={captureInvitationLinkFromHashChange} />

<svelte:head>
	<meta name="robots" content="noindex" />
	<meta name="referrer" content="no-referrer" />
</svelte:head>

{#snippet notes()}
	<p>
		<a href={resolveHelpEntryPath({ kind: 'article', slug: 'private-alpha' })}>
			{m.access_private_alpha_link()}
		</a>
	</p>
{/snippet}

{#snippet introduction()}
	<p>{m.invitation_lead()}</p>
	{#if session.status === 'signed-in' && session.account}
		<Notice title={m.invitation_title()}>
			{m.invitation_signed_in({ name: session.account.displayName })}
		</Notice>
	{/if}
{/snippet}

{#if closed}
	<AuthPage title={m.invitation_title()} heading={m.registration_closed_title()} aside={notes}>
		<Notice title={m.registration_closed_title()}>
			{m.registration_closed()}
			<a href={resolve('/login')}>{m.account_sign_in()}</a>
		</Notice>
	</AuthPage>
{:else}
	{#key linkReads}
		<InvitationSignUp
			title={m.invitation_title()}
			heading={m.invitation_enter_title()}
			initialCode={linkedCode}
			{introduction}
			{notes}
		/>
	{/key}
{/if}
