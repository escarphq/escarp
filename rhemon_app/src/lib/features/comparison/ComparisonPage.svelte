<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveComparisonPath } from '#lib/features/articles/address.ts';
	import HistoryPage from '#lib/features/articles/HistoryPage.svelte';
	import { displayArticleTitle } from '#lib/features/articles/title.ts';
	import type { DocumentMedia } from '#lib/features/media/document-media.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { Comparison } from './api.ts';
	import ChangedSections from './ChangedSections.svelte';
	import ChangeList from './ChangeList.svelte';
	import ComparisonNotice from './ComparisonNotice.svelte';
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
	{#snippet margin()}
		<ChangedSections {changes} language={article.language} />
	{/snippet}
	<div class="overview">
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
	</div>
	{#key `${from?.id}:${to.id}`}
		<section class="changes" aria-labelledby="changes-title">
			<h2 id="changes-title">{m.comparison_changes_title()}</h2>
			{#if from && isSingleEdit && changes.length > 0}
				<RevertAction {comparison} olderVersion={from} />
			{/if}
			{#if isSameVersion}
				<ComparisonNotice title={m.comparison_same_title()} text={m.comparison_same_text()} />
			{:else if changes.length === 0 && !truncated}
				<ComparisonNotice title={m.comparison_empty_title()} text={m.comparison_empty_text()} />
			{:else if !from}
				<p class="note">{m.comparison_first_text()}</p>
			{/if}
			{#if truncated}
				<ComparisonNotice
					title={m.comparison_truncated_title()}
					text={m.comparison_truncated_text()}
				/>
			{/if}
			{#if changes.length > 0}
				<ChangeList {changes} language={article.language} {media} />
			{/if}
		</section>
	{/key}
</HistoryPage>

<style>
	.overview,
	.versions {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3) var(--space-6);
	}

	.changes {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
		padding-block-start: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	h2 {
		font-size: var(--font-size-section);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	@media (width >= 48rem) {
		.versions {
			grid-template-columns: none;
			grid-auto-flow: column;
			grid-auto-columns: minmax(0, 1fr);
		}
	}
</style>
