<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { RHEMON_STUDIO_ENABLED } from '$app/env/public';
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import TabBar from '#lib/components/encyclopedia/TabBar.svelte';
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
		{
			id: 'article',
			label: m.article_tab_article(),
			href: resolveArticlePath(address),
			current: active === 'article'
		},
		{
			id: 'discussion',
			label: m.article_tab_discussion(),
			href: resolveDiscussionPath(address),
			current: active === 'discussion'
		},
		{
			id: 'history',
			label: m.article_tab_history(),
			href: resolveHistoryPath(address),
			current: active === 'history'
		},
		...(RHEMON_STUDIO_ENABLED ? [{ id: 'edit', label: m.article_tab_edit(), href: editHref }] : [])
	]);

	const offersProtection = $derived(
		session.status === 'signed-in' && protectionState?.protection === null
	);
</script>

{#snippet articleTools()}
	{#if offersProtection}
		<ProtectArticleLink article={createArticleReference(address)} />
	{/if}
	{#if watch.watching !== null}
		<WatchToggle {watch} />
	{/if}
	{@render tools?.()}
{/snippet}

<TabBar
	label={m.article_tab_article()}
	tabs={views}
	tools={tools || offersProtection || watch.watching !== null ? articleTools : undefined}
/>
{#if watch.failure}
	<WatchFailure failure={watch.failure} />
{/if}
<ProtectionNotice {address} bind:loadedState={protectionState} />
