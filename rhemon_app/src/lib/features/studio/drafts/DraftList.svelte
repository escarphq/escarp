<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { onMount } from 'svelte';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import { draftApi } from '#lib/features/drafts/api.ts';
	import { STUDIO_ROUTES, type EditorRoutes } from '../editor-routes.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import {
		loadOwnDrafts,
		resolveDraftPath,
		type DraftEntry,
		type DraftListing,
		type DraftLocation
	} from './draft-entries.ts';
	import { describeLanguage } from './languages.ts';
	import { localDrafts } from './local-drafts.ts';
	import { describeFailure } from './messages.ts';

	interface Props {
		onopen?: () => void;
		routes?: EditorRoutes;
		emptyText?: string;
		headingLevel?: 2 | 3;
	}

	const KIND_LABELS: Readonly<Record<DraftLocation['kind'], string>> = {
		article: m.studio_drafts_kind_article(),
		draft: m.studio_drafts_kind_new(),
		new: m.studio_drafts_kind_new(),
		profile: m.studio_document_kind_profile()
	};

	let {
		onopen,
		routes = STUDIO_ROUTES,
		emptyText = m.studio_drafts_none(),
		headingLevel = 3
	}: Props = $props();

	let listing = $state.raw<DraftListing | undefined>();

	function describeKind({ location, translation }: DraftEntry): string {
		if (!translation) return KIND_LABELS[location.kind];
		return m.studio_drafts_translation({ language: describeLanguage(translation.language) });
	}

	async function load() {
		listing = undefined;
		listing = await loadOwnDrafts(draftApi, localDrafts);
	}

	onMount(() => void load());
</script>

<section class="drafts" aria-label={m.studio_drafts_title()} aria-busy={!listing}>
	<svelte:element this={`h${headingLevel}`} class="heading">
		{m.studio_drafts_title()}
	</svelte:element>
	{#if !listing}
		<p class="note">{m.studio_drafts_loading()}</p>
	{:else if listing.kind === 'signed-out'}
		<p class="note">
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<a href={resolveSignInPath(routes.home())}>{m.studio_action_sign_in()}</a>
			{m.studio_drafts_sign_in_rest()}
		</p>
	{:else if listing.kind === 'failed'}
		<div class="failed" role="alert">
			<p>{m.studio_drafts_failed({ message: describeFailure(listing.failure) })}</p>
			<ActionButton onclick={() => void load()}>{m.studio_action_try_again()}</ActionButton>
		</div>
	{:else if listing.entries.length === 0}
		<p class="note">{emptyText}</p>
	{:else}
		<ul>
			{#each listing.entries as entry (entry.key)}
				{@const path = resolveDraftPath(entry.location, routes)}
				<li>
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a class="entry" href={path} onclick={() => onopen?.()}>
						<span class="title">{entry.title || m.studio_untitled()}</span>
						<span class="meta">
							{describeKind(entry)} ·
							{formatRevisionTimestamp(entry.updatedAt)}
						</span>
						{#if entry.unsaved}
							<span class="unsaved">{m.studio_drafts_unsaved()}</span>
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

	.heading {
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
