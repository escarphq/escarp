<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { draftApi } from '#lib/features/drafts/api.ts';
	import { UNTITLED } from '../session/document-info.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import { mergeDraftEntries, type DraftEntry, type DraftLocation } from './draft-entries.ts';
	import { localDrafts, type LocalDraft } from './local-drafts.ts';
	import { describeFailure } from './messages.ts';

	interface Props {
		onopen?: () => void;
	}

	type Listing =
		| { kind: 'loading' }
		| { kind: 'signed-out' }
		| { kind: 'failed'; message: string }
		| { kind: 'ready'; entries: readonly DraftEntry[] };

	const KIND_LABELS: Readonly<Record<DraftLocation['kind'], string>> = {
		article: 'Published article',
		draft: 'New article',
		new: 'New article',
		profile: 'Profile page'
	};

	let { onopen }: Props = $props();

	let listing = $state.raw<Listing>({ kind: 'loading' });

	function resolveLocation(location: DraftLocation): string {
		switch (location.kind) {
			case 'article':
				return resolve('/studio/[article]', { article: location.articleId });
			case 'draft':
				return resolve('/studio/drafts/[draft]', { draft: location.draftId });
			case 'new':
				return `${resolve('/studio/drafts/new')}?id=${location.id}`;
			case 'profile':
				return resolve('/studio/drafts/profile');
		}
	}

	async function listLocalDrafts(accountId: string): Promise<LocalDraft[]> {
		try {
			return await localDrafts.listPending(accountId);
		} catch (error) {
			console.warn('Changes stored in this browser could not be listed.', error);
			return [];
		}
	}

	async function load() {
		listing = { kind: 'loading' };
		const lookup = await draftApi.loadCredentials();
		if (lookup.kind === 'signed-out') {
			listing = { kind: 'signed-out' };
			return;
		}
		const drafts = lookup.kind === 'failed' ? lookup : await draftApi.list();
		if ('failure' in drafts) {
			listing = { kind: 'failed', message: describeFailure(drafts.failure) };
			return;
		}
		if (lookup.kind === 'failed') return;
		const local = await listLocalDrafts(lookup.credentials.account.id);
		listing = { kind: 'ready', entries: mergeDraftEntries(drafts.value, local) };
	}

	onMount(() => void load());
</script>

<section class="drafts" aria-label="Your drafts" aria-busy={listing.kind === 'loading'}>
	<h3>Your drafts</h3>
	{#if listing.kind === 'loading'}
		<p class="note">Loading drafts…</p>
	{:else if listing.kind === 'signed-out'}
		<p class="note"><a href={resolve('/login')}>Sign in</a> to save and find your drafts.</p>
	{:else if listing.kind === 'failed'}
		<div class="failed" role="alert">
			<p>Your drafts could not be loaded. {listing.message}</p>
			<ActionButton onclick={() => void load()}>Try again</ActionButton>
		</div>
	{:else if listing.entries.length === 0}
		<p class="note">You have no drafts. Changes you make in Studio appear here.</p>
	{:else}
		<ul>
			{#each listing.entries as entry (entry.key)}
				<li>
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a class="entry" href={resolveLocation(entry.location)} onclick={() => onopen?.()}>
						<span class="title">{entry.title || UNTITLED}</span>
						<span class="meta">
							{KIND_LABELS[entry.location.kind]} ·
							{formatRevisionTimestamp(entry.updatedAt)}
						</span>
						{#if entry.unsaved}
							<span class="unsaved">Unsaved changes in this browser</span>
						{/if}
					</a>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	.drafts {
		display: grid;
		gap: var(--studio-gap-4);
		min-block-size: 0;
	}

	h3 {
		font-size: var(--studio-font-size);
	}

	.note {
		color: var(--studio-text-muted);
	}

	.note a {
		color: var(--studio-accent-text);
	}

	.failed {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
	}

	ul {
		display: grid;
		max-block-size: 18rem;
		margin: 0;
		padding: 0;
		overflow-y: auto;
		list-style: none;
	}

	.entry {
		display: grid;
		gap: var(--studio-gap-1);
		padding: var(--studio-gap-4);
		border-radius: var(--studio-radius);
		color: var(--studio-text);
		text-decoration: none;
	}

	.entry:hover,
	.entry:focus-visible {
		background-color: var(--studio-hover);
	}

	.title {
		overflow: hidden;
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.meta {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.unsaved {
		color: var(--studio-warning);
		font-size: var(--studio-font-size-sm);
	}
</style>
