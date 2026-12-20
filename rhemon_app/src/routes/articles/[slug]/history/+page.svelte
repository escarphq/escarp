<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import ArticleLanguageLine from '#lib/features/articles/ArticleLanguageLine.svelte';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import RevisionHistory from '#lib/features/articles/RevisionHistory.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<HistoryPage
	slug={data.slug}
	articleTitle={data.title}
	language={data.page.language}
	pageTitle={m.revision_history_title({ title: data.title })}
	canonicalPath={resolve('/articles/[slug]/history', { slug: data.slug })}
	heading={m.revision_history()}
	explanation={m.revision_history_explanation()}
>
	<ArticleLanguageLine
		slug={data.slug}
		language={data.page.language}
		changedAt={data.languageChangedAt}
	/>
	<RevisionHistory
		slug={data.slug}
		currentRevisionId={data.currentRevisionId}
		page={data.page}
		isFirstPage={data.isFirstPage}
	/>
</HistoryPage>
