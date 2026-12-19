<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import { shortenDescription } from '#lib/features/articles/metadata.ts';
	import ProfileHeader from '#lib/features/profiles/ProfileHeader.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const profile = $derived(data.profile);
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
	<meta property="og:site_name" content="Escarp" />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={description} />
	<meta property="og:url" content={canonicalUrl} />
	<meta property="profile:username" content={profile.username} />
</svelte:head>

<PageLayout {title}>
	<div class="profile">
		<ProfileHeader {profile} />
	</div>
</PageLayout>

<style>
	.profile {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-7);
		max-inline-size: var(--size-settings-content);
	}
</style>
