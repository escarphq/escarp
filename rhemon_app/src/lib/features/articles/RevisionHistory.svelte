<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import RevertedNote from '#lib/features/comparison/RevertedNote.svelte';
	import {
		chooseVersions,
		listOtherPageVersions,
		type SelectedVersions,
		type VersionSide
	} from '#lib/features/comparison/selection.ts';
	import VersionRadios from '#lib/features/comparison/VersionRadios.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import {
		resolveArticlePath,
		resolveComparisonFormPath,
		resolveComparisonPath,
		resolveHistoryPath,
		resolveRevisionPath
	} from './address.ts';
	import type { RevisionInfo, RevisionPage } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';
	import HistoryEntryLine from './HistoryEntryLine.svelte';
	import HistoryList from './HistoryList.svelte';
	import HistoryPagination from './HistoryPagination.svelte';

	interface Props {
		page: RevisionPage;
		isFirstPage: boolean;
		selected?: SelectedVersions;
	}

	const NO_VERSIONS: SelectedVersions = {};
	const MIN_VERSIONS_FOR_SECOND_BUTTON = 10;

	let { page, isFirstPage, selected = NO_VERSIONS }: Props = $props();

	let selection = $derived(chooseVersions(page, selected));
	let isChosen = $derived(selected.from !== undefined || selected.to !== undefined);

	const otherPageVersions = $derived(listOtherPageVersions(page, selected));
	const canCompare = $derived(page.revisions.length + otherPageVersions.length > 1);
	const keptSelection = $derived(isChosen ? selection : undefined);

	const direction = $derived(getContentDirection(page.language));

	function select(side: VersionSide, id: string) {
		selection = { ...selection, [side]: id };
		isChosen = true;
	}

	function findCreationTime(revisionId: string): string | undefined {
		return page.revisions.find(({ id }) => id === revisionId)?.createdAt;
	}

	function listSides({ id }: RevisionInfo): VersionSide[] {
		return (['from', 'to'] as const).filter((side) => selected[side]?.id === id);
	}
</script>

{#snippet compareButton()}
	<Button type="submit">{m.comparison_choose_submit()}</Button>
{/snippet}

{#snippet details(revision: RevisionInfo)}
	<div class="details">
		<HistoryEntryLine author={revision.author}>
			<a
				href={revision.id === page.headRevisionId
					? resolveArticlePath(page)
					: resolveRevisionPath(page, revision.id)}
			>
				<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
			</a>
			{#if revision.id === page.headRevisionId}
				<span class="current">{m.revision_current()}</span>
			{/if}
		</HistoryEntryLine>
		{#if revision.summaryRedacted}
			<p class="summary missing">{m.revision_summary_removed()}</p>
		{:else if revision.summary}
			<p class="summary" lang={page.language} dir={direction}>{revision.summary}</p>
		{:else if !revision.restoredFrom && !revision.revertedRevisionId}
			<p class="summary missing">{m.revision_no_summary()}</p>
		{/if}
		{#if revision.restoredFrom}
			<p class="summary">
				<a href={resolveRevisionPath(page, revision.restoredFrom.revisionId)}>
					{m.revision_restored_from({
						date: formatRevisionTimestamp(revision.restoredFrom.createdAt)
					})}
				</a>
			</p>
		{/if}
		{#if revision.revertedRevisionId}
			<p class="summary">
				<RevertedNote
					address={page}
					revertedRevisionId={revision.revertedRevisionId}
					createdAt={findCreationTime(revision.revertedRevisionId)}
				/>
			</p>
		{/if}
		{#if revision.parentId}
			<p class="summary">
				<a href={resolveComparisonPath(page, { from: revision.parentId, to: revision.id })}>
					{m.comparison_entry_link()}
					<span class="visually-hidden">
						{m.comparison_entry_link_date({ date: formatRevisionTimestamp(revision.createdAt) })}
					</span>
				</a>
			</p>
		{/if}
	</div>
{/snippet}

{#snippet history()}
	<HistoryList entries={page.revisions} emptyText={m.revision_history_empty()}>
		{#snippet entry(revision: RevisionInfo)}
			{#if canCompare}
				<div class="choice">
					<VersionRadios
						{revision}
						headRevisionId={page.headRevisionId}
						{selection}
						onselect={select}
					/>
					{@render details(revision)}
				</div>
			{:else}
				{@render details(revision)}
			{/if}
		{/snippet}
	</HistoryList>
{/snippet}

{#if canCompare}
	<form action={resolveComparisonFormPath(page)} autocomplete="off">
		<div class="compare">
			<p>{m.comparison_choose_explanation()}</p>
			{@render compareButton()}
		</div>
		<div class="columns" aria-hidden="true">
			<span>{m.comparison_choose_older_short()}</span>
			<span>{m.comparison_choose_newer_short()}</span>
		</div>
		{#each otherPageVersions as revision (revision.id)}
			<div class="choice other-page">
				<VersionRadios
					{revision}
					headRevisionId={page.headRevisionId}
					{selection}
					sides={listSides(revision)}
					onselect={select}
				/>
				<p class="summary">
					{m.comparison_choose_other_page()}
					<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
				</p>
			</div>
		{/each}
		{@render history()}
		{#if page.revisions.length >= MIN_VERSIONS_FOR_SECOND_BUTTON}
			<div class="compare">{@render compareButton()}</div>
		{/if}
	</form>
{:else}
	{@render history()}
{/if}

{#if !isFirstPage || page.nextCursor}
	<HistoryPagination label={m.revision_history_pages()}>
		{#if !isFirstPage}
			<a href={resolveHistoryPath(page, undefined, keptSelection)}>{m.revision_newest()}</a>
		{/if}
		{#if page.nextCursor}
			<a href={resolveHistoryPath(page, page.nextCursor, keptSelection)}>{m.revision_older()}</a>
		{/if}
	</HistoryPagination>
{/if}

<style>
	form {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}

	.compare {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.compare p {
		flex: 1 1 var(--size-settings-navigation);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.columns {
		display: grid;
		grid-template-columns: repeat(2, var(--size-version-choice));
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
		text-align: center;
	}

	.choice {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr);
		align-items: start;
		gap: var(--space-2);
	}

	.other-page {
		align-items: center;
		padding-block: var(--space-2);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
	}

	.details {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-1);
	}

	a:has(time) {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
	}

	a:has(time):hover {
		text-decoration: underline;
	}

	.current {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-accent);
		border-radius: var(--radius-sm);
		color: var(--color-accent);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-normal);
	}

	.summary {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.missing {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
