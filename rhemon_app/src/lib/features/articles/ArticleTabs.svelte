<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import type { ProtectionState } from '#lib/features/protection/api.ts';
	import ProtectArticleLink from '#lib/features/protection/ProtectArticleLink.svelte';
	import ProtectionNotice from '#lib/features/protection/ProtectionNotice.svelte';
	import { ArticleWatch } from '#lib/features/watchlist/article-watch.svelte.ts';
	import WatchFailure from '#lib/features/watchlist/WatchFailure.svelte';
	import WatchToggle from '#lib/features/watchlist/WatchToggle.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		createArticleReference,
		resolveArticlePath,
		resolveDiscussionPath,
		resolveHistoryPath,
		type ArticleAddress
	} from './address.ts';

	type ArticleView = 'article' | 'history' | 'discussion';

	interface Props {
		address: ArticleAddress;
		active: ArticleView | null;
		tools?: Snippet;
	}

	let { address, active, tools }: Props = $props();

	const session = getAccountSession();
	const watchableArticle = $derived(active === null ? null : createArticleReference(address));
	const watch = new ArticleWatch(session, () => watchableArticle);
	let protectionState = $state<ProtectionState | null>(null);
	const editPath = $derived(
		resolve('/edit/[article]', { article: createArticleReference(address) })
	);
	const editHref = $derived(
		session.status === 'signed-out' ? resolveSignInPath(editPath) : editPath
	);

	const views = $derived([
		{ id: 'article', label: m.article_tab_article(), href: resolveArticlePath(address) },
		{
			id: 'discussion',
			label: m.article_tab_discussion(),
			href: resolveDiscussionPath(address)
		},
		{
			id: 'history',
			label: m.article_tab_history(),
			href: resolveHistoryPath(address)
		}
	] satisfies { id: ArticleView; label: string; href: string }[]);
</script>

<div class="article-tabs">
	<nav aria-label={m.article_tab_article()}>
		<ul>
			{#each views as view (view.id)}
				<li>
					<a href={view.href} aria-current={view.id === active ? 'page' : undefined}>
						{view.label}
					</a>
				</li>
			{/each}
			{#if RHEMON_STUDIO_ENABLED}
				<li>
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a href={editHref}>{m.article_tab_edit()}</a>
				</li>
			{/if}
			{#if session.status === 'signed-in' && protectionState?.protection === null}
				<ProtectArticleLink article={createArticleReference(address)} />
			{/if}
		</ul>
	</nav>
	{#if tools || watch.watching !== null}
		<div class="tools">
			{#if watch.watching !== null}
				<WatchToggle {watch} />
			{/if}
			{@render tools?.()}
		</div>
	{/if}
</div>
{#if watch.failure}
	<WatchFailure failure={watch.failure} />
{/if}
<ProtectionNotice {address} bind:loadedState={protectionState} />

<style>
	.article-tabs {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--space-2) var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	ul {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-5);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 transparent;
		transition:
			color var(--duration-fast) var(--easing-standard),
			box-shadow var(--duration-fast) var(--easing-standard);
	}

	a:hover {
		color: var(--color-text);
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 var(--color-border);
	}

	a[aria-current='page'] {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		box-shadow: inset 0 calc(-1 * var(--border-width-thick)) 0 var(--color-accent);
	}

	@media (width < 40rem) {
		ul {
			column-gap: var(--space-4);
		}
	}

	.tools {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		padding-block-end: var(--space-2);
	}
</style>
