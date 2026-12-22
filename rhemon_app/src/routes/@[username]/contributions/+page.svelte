<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageFrame from '#lib/components/encyclopedia/PageFrame.svelte';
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

{#snippet tabs()}
	<ProfileTabs username={profile.username} active="contributions" />
{/snippet}

<PageFrame {title} {tabs}>
	<div class="contributions-page">
		<ProfileHeader {profile} introducesDocument />
		<div class="contributions">
			<h1>{m.changes_contributions_title()}</h1>
			<p class="lead">{m.changes_contributions_lead()}</p>
			<div class="changes">
				<ChangesView
					{data}
					{basePath}
					emptyText={m.changes_contributions_empty()}
					paginationLabel={m.changes_contributions_pages()}
					showsActor={false}
				/>
			</div>
		</div>
	</div>
</PageFrame>

<style>
	.contributions-page {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-5);
	}

	.contributions {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		padding-block-start: var(--space-4);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	h1 {
		font-size: var(--font-size-section);
	}

	.lead {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.changes {
		min-inline-size: 0;
		margin-block-start: var(--space-2);
	}

	@media (width >= 67rem) {
		.contributions {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
			grid-template-rows: auto 1fr;
			column-gap: var(--gap-margin-column);
		}

		h1,
		.changes {
			grid-column: 2;
		}

		.lead {
			grid-area: 1 / 1 / span 2;
		}
	}
</style>
