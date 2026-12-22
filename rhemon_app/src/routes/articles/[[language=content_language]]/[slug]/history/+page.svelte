<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveHistoryPath } from '#lib/features/articles/address.ts';
	import ArticleLanguageLine from '#lib/features/articles/ArticleLanguageLine.svelte';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import RevisionHistory from '#lib/features/articles/RevisionHistory.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HistoryPage
	article={data.page}
	pageTitle={m.revision_history_title({ title: displayArticleTitle(data.page.title) })}
	canonicalPath={resolveHistoryPath(data.page)}
	heading={m.revision_history()}
	explanation={m.revision_history_explanation()}
>
	{#snippet margin()}
		<ArticleLanguageLine article={data.page} changedAt={data.addressChangedAt} />
	{/snippet}
	<RevisionHistory page={data.page} isFirstPage={data.isFirstPage} selected={data.selected} />
</HistoryPage>
