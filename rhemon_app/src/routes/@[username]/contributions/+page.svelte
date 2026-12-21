<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import ChangesView from '#lib/features/changes/ChangesView.svelte';
	import { hasFilter } from '#lib/features/changes/query.ts';
	import ProfileHeader from '#lib/features/profiles/ProfileHeader.svelte';
	import ProfileTabs from '#lib/features/profiles/ProfileTabs.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const profile = $derived(data.profile);
	const basePath = $derived(resolve('/@[username]/contributions', { username: profile.username }));
	const title = $derived(
		m.changes_contributions_window_title({
			name: profile.displayName,
			username: profile.username
		})
	);
	const isIndexable = $derived(data.query.cursor === null && !hasFilter(data.query));
</script>

<svelte:head>
	<meta
		name="description"
		content={m.changes_contributions_description({
			name: profile.displayName,
			username: profile.username
		})}
	/>
	<link rel="canonical" href={new URL(basePath, page.url.origin).href} />
	{#if !isIndexable}
		<meta name="robots" content="noindex" />
	{/if}
</svelte:head>

<PageLayout {title}>
	<div class="contributions-page">
		<ProfileHeader {profile} introducesDocument />
		<ProfileTabs username={profile.username} active="contributions" />
		<div class="contributions">
			<header>
				<h1>{m.changes_contributions_title()}</h1>
				<p>{m.changes_contributions_lead()}</p>
			</header>
			<ChangesView
				{data}
				{basePath}
				emptyText={m.changes_contributions_empty()}
				paginationLabel={m.changes_contributions_pages()}
				showsActor={false}
			/>
		</div>
	</div>
</PageLayout>

<style>
	.contributions-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	.contributions {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--measure-reading);
	}

	header {
		display: grid;
		gap: var(--space-1);
	}

	h1 {
		font-size: var(--font-size-2xl);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
	}

	header p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
	}
</style>
