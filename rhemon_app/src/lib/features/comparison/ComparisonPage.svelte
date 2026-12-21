<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveComparisonPath } from '#lib/features/articles/address.ts';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comparison } from './api.ts';
	import ChangeList from './ChangeList.svelte';
	import ComparisonNavigation from './ComparisonNavigation.svelte';
	import RevertAction from './RevertAction.svelte';
	import VersionSummary from './VersionSummary.svelte';

	interface Props {
		comparison: Comparison;
		headRevisionId: string;
		nextRevisionId: string | null;
		media: DocumentMedia;
	}

	let { comparison, headRevisionId, nextRevisionId, media }: Props = $props();

	const { article, from, to, changes, truncated } = $derived(comparison);
	const isSameVersion = $derived(from?.id === to.id);
	const isSingleEdit = $derived(from !== null && to.parentId === from.id);
</script>

<HistoryPage
	{article}
	pageTitle={m.comparison_page_title({ title: displayArticleTitle(article.title) })}
	canonicalPath={resolveComparisonPath(article, { from: from?.id, to: to.id })}
	heading={m.comparison_title()}
	explanation={m.comparison_explanation()}
>
	<div class="versions">
		{#if from}
			<VersionSummary
				label={m.comparison_older_version()}
				address={article}
				revision={from}
				isCurrent={from.id === headRevisionId}
			/>
		{/if}
		<VersionSummary
			label={from ? m.comparison_newer_version() : m.comparison_first_version()}
			address={article}
			revision={to}
			isCurrent={to.id === headRevisionId}
		/>
	</div>
	<ComparisonNavigation {comparison} {nextRevisionId} />
	{#key `${from?.id}:${to.id}`}
		{#if from && isSingleEdit && changes.length > 0}
			<RevertAction {comparison} olderVersion={from} />
		{/if}
		<section class="changes" aria-labelledby="changes-title">
			<h2 id="changes-title">{m.comparison_changes_title()}</h2>
			{#if isSameVersion}
				<Notice title={m.comparison_same_title()}>{m.comparison_same_text()}</Notice>
			{:else if changes.length === 0 && !truncated}
				<Notice title={m.comparison_empty_title()}>{m.comparison_empty_text()}</Notice>
			{:else if !from}
				<p class="note">{m.comparison_first_text()}</p>
			{/if}
			{#if truncated}
				<Notice title={m.comparison_truncated_title()}>{m.comparison_truncated_text()}</Notice>
			{/if}
			{#if changes.length > 0}
				<ChangeList {changes} language={article.language} {media} />
			{/if}
		</section>
	{/key}
</HistoryPage>

<style>
	.versions,
	.changes {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	.changes {
		gap: var(--space-5);
	}

	h2 {
		font-size: var(--font-size-xl);
	}

	.note {
		color: var(--color-text-muted);
	}

	@media (width >= 48rem) {
		.versions {
			grid-template-columns: none;
			grid-auto-flow: column;
			grid-auto-columns: minmax(0, 1fr);
		}
	}
</style>
