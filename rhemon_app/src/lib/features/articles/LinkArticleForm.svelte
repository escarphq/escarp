<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import { MAX_SEARCH_LENGTH } from '#lib/features/search/api.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ArticleVersion } from './api.ts';
	import { displayArticleTitle, isTitleMissing } from './title.ts';
	import { findLinkCandidates, listLinkCandidates, type LinkCandidate } from './link-candidates.ts';

	interface Props {
		versions: readonly ArticleVersion[];
		busy: boolean;
		onlink: (candidate: LinkCandidate) => Promise<boolean>;
	}

	let { versions, busy, onlink }: Props = $props();

	let query = $state('');
	let searching = $state(false);
	let searchFailed = $state(false);
	let linkingId = $state<string | null>(null);
	let found = $state.raw<LinkCandidate[] | null>(null);

	const candidates = $derived(found === null ? null : listLinkCandidates(found, versions));

	async function search(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (searching || query.trim() === '') return;
		searching = true;
		searchFailed = false;
		const result = await findLinkCandidates(fetch, query);
		searchFailed = !result.ok;
		found = result.ok ? result.candidates : null;
		searching = false;
	}

	async function link(candidate: LinkCandidate): Promise<void> {
		if (busy) return;
		linkingId = candidate.id;
		if (await onlink(candidate)) {
			found = null;
			query = '';
		}
		linkingId = null;
	}
</script>

<section aria-labelledby="link-heading">
	<h2 id="link-heading">{m.language_versions_link_heading()}</h2>
	<form onsubmit={search}>
		<div class="query">
			<TextField
				label={m.language_versions_link_query()}
				bind:value={query}
				maxlength={MAX_SEARCH_LENGTH}
				autocomplete="off"
			/>
		</div>
		<Button type="submit" pending={searching}>{m.language_versions_link_search()}</Button>
	</form>
	<div role="status">
		{#if searchFailed}
			<p class="note">{m.language_versions_search_failed()}</p>
		{:else if candidates?.length === 0}
			<p class="note">{m.language_versions_link_none()}</p>
		{:else if candidates}
			<p class="note">{m.language_versions_link_found({ count: candidates.length })}</p>
		{/if}
	</div>
	{#if candidates && candidates.length > 0}
		<ul aria-label={m.language_versions_link_results()}>
			{#each candidates as candidate (candidate.id)}
				<li>
					<span
						class="title"
						lang={isTitleMissing(candidate.title) ? undefined : candidate.language}
						dir={isTitleMissing(candidate.title)
							? undefined
							: getContentDirection(candidate.language)}
					>
						{displayArticleTitle(candidate.title)}
					</span>
					<span class="language">{formatLanguageName(candidate.language)}</span>
					<Button
						class="link"
						pending={linkingId === candidate.id}
						aria-disabled={busy ? 'true' : undefined}
						aria-label={m.language_versions_link_label({
							article: displayArticleTitle(candidate.title)
						})}
						onclick={() => void link(candidate)}
					>
						{m.language_versions_link()}
					</Button>
				</li>
			{/each}
		</ul>
	{/if}
</section>

<style>
	section {
		display: grid;
		gap: var(--space-3);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	h2 {
		font-size: var(--font-size-section);
	}

	form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-3);
		max-inline-size: var(--measure-reading);
		font-size: var(--font-size-sm);
	}

	.query {
		flex: 1 1 14rem;
		min-inline-size: 0;
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	[role='status']:empty {
		position: absolute;
	}

	ul {
		margin: 0;
		padding: 0;
		list-style: none;
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		padding-block: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.title {
		font-weight: var(--font-weight-medium);
		overflow-wrap: anywhere;
	}

	.language {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	li > :global(.link) {
		margin-inline-start: auto;
	}
</style>
