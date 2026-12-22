<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import { resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import type { Thread } from '#lib/features/discussions/api.ts';
	import DiscussionOutline from '#lib/features/discussions/DiscussionOutline.svelte';
	import DiscussionView from '#lib/features/discussions/DiscussionView.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let threads = $derived<readonly Thread[]>(data.discussion.threads);

	function followThreads(live: readonly Thread[]) {
		threads = live;
	}
</script>

<HistoryPage
	article={data.article}
	pageTitle={m.discussion_page_title({ title: displayArticleTitle(data.article.title) })}
	canonicalPath={resolveDiscussionPath(data.article)}
	heading={m.discussion_title()}
	explanation={m.discussion_explanation()}
	active="discussion"
>
	{#snippet margin()}
		<DiscussionOutline {threads} />
	{/snippet}
	{#key data.discussion}
		<DiscussionView
			page={data.discussion}
			address={data.article}
			reference={data.reference}
			origin={page.url.origin}
			isFirstPage={data.isFirstPage}
			onthreadsready={followThreads}
		/>
	{/key}
</HistoryPage>
