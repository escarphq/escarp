<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { shortenDescription } from '#lib/features/articles/metadata.ts';
	import Notice from '#lib/components/ui/Notice.svelte';
	import RetryButton from '#lib/components/ui/RetryButton.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { createFormulaResolver } from '#lib/features/formulas/document-formulas.ts';
	import {
		createMediaProblemResolver,
		createMediaResolver
	} from '#lib/features/media/document-media.ts';
	import PrivateDocumentNotice from '#lib/features/profiles/PrivateDocumentNotice.svelte';
	import ProfileLicence from '#lib/features/profiles/ProfileLicence.svelte';
	import ProfileTabs from '#lib/features/profiles/ProfileTabs.svelte';
	import ProfileView from '#lib/features/profiles/ProfileView.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const session = getAccountSession();
	const profile = $derived(data.profile);
	const isOwnProfile = $derived(session.account?.username === profile.username);
	const title = $derived(`${profile.displayName} (@${profile.username})`);
	const description = $derived(
		profile.biography
			? shortenDescription(profile.biography.replace(/\s+/g, ' '))
			: m.profile_description({ name: profile.displayName, username: profile.username })
	);
	const canonicalUrl = $derived(
		new URL(resolve('/@[username]', { username: profile.username }), page.url.origin).href
	);
</script>

<svelte:head>
	<link rel="canonical" href={canonicalUrl} />
	<meta name="description" content={description} />
	<meta property="og:type" content="profile" />
	<meta property="og:site_name" content="Rhemon" />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={description} />
	<meta property="og:url" content={canonicalUrl} />
	<meta property="profile:username" content={profile.username} />
</svelte:head>

{#snippet editLink()}
	<a class="edit" href={resolve('/settings/profile')}>{m.profile_edit()}</a>
	{#if RHEMON_STUDIO_ENABLED}
		<a class="edit" href={resolve('/studio/drafts/profile')}>{m.profile_design_page()}</a>
	{/if}
{/snippet}

{#snippet sections()}
	<ProfileTabs username={profile.username} active="profile" />
{/snippet}

<PageLayout {title}>
	<ProfileView
		{profile}
		document={data.content.status === 'published' ? data.content.document : null}
		language={data.content.status === 'published' ? data.content.language : undefined}
		resolveMedia={createMediaResolver(data.media)}
		describeMediaProblem={createMediaProblemResolver(data.media)}
		resolveFormula={data.formulas && createFormulaResolver(data.formulas)}
		actions={isOwnProfile ? editLink : undefined}
		{sections}
	/>
	{#if data.content.status === 'published' && data.content.licence}
		<footer class="document-state"><ProfileLicence licence={data.content.licence} /></footer>
	{:else if data.content.status === 'unavailable'}
		<div class="document-state">
			<Notice title={m.profile_document_unavailable_title()}>
				<p>{m.profile_document_unavailable_message()}</p>
				<RetryButton />
			</Notice>
		</div>
	{:else if isOwnProfile && data.content.status === 'none'}
		<div class="document-state"><PrivateDocumentNotice /></div>
	{/if}
</PageLayout>

<style>
	.edit {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		padding-inline: var(--space-4);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	.edit:hover {
		background-color: var(--color-surface-muted);
		color: var(--color-text);
	}

	.document-state {
		margin-block-start: var(--space-6);
	}
</style>
