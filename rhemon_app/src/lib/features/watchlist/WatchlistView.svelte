<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { CursorList } from '#lib/features/console/cursor-list.svelte.ts';
	import CursorListView from '#lib/features/console/CursorListView.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadWatchlist, type WatchedArticle } from './api.ts';
	import WatchlistEntry from './WatchlistEntry.svelte';

	const list = new CursorList<WatchedArticle>(loadWatchlist);

	onMount(() => void list.reload());
</script>

<div class="watchlist">
	<CursorListView
		{list}
		label={m.account_watchlist()}
		failureTitle={m.watchlist_failed()}
		empty={m.watchlist_empty()}
	>
		{#snippet entry(watched: WatchedArticle)}
			<WatchlistEntry entry={watched} />
		{/snippet}
	</CursorListView>
	{#if list.items?.length === 0 && !list.failure}
		<p class="hint">
			{m.watchlist_empty_hint({ action: m.watchlist_watch() })}
			<a href={resolve('/search')}>{m.watchlist_find_article()}</a>
		</p>
	{/if}
</div>

<style>
	.watchlist {
		display: grid;
		gap: var(--space-2);
	}

	.watchlist > :global(*) {
		min-inline-size: 0;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
