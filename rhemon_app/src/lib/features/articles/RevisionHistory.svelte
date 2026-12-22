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
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		resolveArticlePath,
		resolveComparisonFormPath,
		resolveComparisonPath,
		resolveHistoryPath,
		resolveRevisionPath
	} from './address.ts';
	import type { RevisionInfo, RevisionPage } from './api.ts';
	import {
		formatRevisionDay,
		formatRevisionMonth,
		formatRevisionTime,
		formatRevisionTimestamp
	} from './format.ts';
	import HistoryPagination from './HistoryPagination.svelte';
	import { groupRevisionsByMonth } from './revision-months.ts';

	interface Props {
		page: RevisionPage;
		isFirstPage: boolean;
		selected?: SelectedVersions;
	}

	const NO_VERSIONS: SelectedVersions = {};

	let { page, isFirstPage, selected = NO_VERSIONS }: Props = $props();

	let selection = $derived(chooseVersions(page, selected));
	let isChosen = $derived(selected.from !== undefined || selected.to !== undefined);

	const otherPageVersions = $derived(listOtherPageVersions(page, selected));
	const canCompare = $derived(page.revisions.length + otherPageVersions.length > 1);
	const keptSelection = $derived(isChosen ? selection : undefined);

	const months = $derived(groupRevisionsByMonth(page.revisions));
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

{#snippet versionText(revision: RevisionInfo)}
	{#if revision.id === page.headRevisionId}
		<strong class="current">{m.revision_current()}</strong>
	{/if}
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
{/snippet}

{#snippet version(revision: RevisionInfo)}
	{#if canCompare}
		<div class="choice">
			<VersionRadios
				{revision}
				headRevisionId={page.headRevisionId}
				{selection}
				onselect={select}
			/>
		</div>
	{/if}
	<div class="origin">
		<a
			class="date"
			href={revision.id === page.headRevisionId
				? resolveArticlePath(page)
				: resolveRevisionPath(page, revision.id)}
		>
			<time datetime={revision.createdAt}>
				<span aria-hidden="true">
					<span class="day">{formatRevisionDay(revision.createdAt)}</span>
					{formatRevisionTime(revision.createdAt)}
				</span>
				<span class="visually-hidden">{formatRevisionTimestamp(revision.createdAt)}</span>
			</time>
		</a>
		{#if revision.author}
			<span class="author">
				<ProfileLink username={revision.author.username} kind={revision.author.kind} />
			</span>
		{/if}
	</div>
	<div class="text">{@render versionText(revision)}</div>
	{#if revision.parentId}
		<a
			class="changes"
			href={resolveComparisonPath(page, { from: revision.parentId, to: revision.id })}
		>
			{m.comparison_entry_link()}
			<span class="visually-hidden">
				{m.comparison_entry_link_date({ date: formatRevisionTimestamp(revision.createdAt) })}
			</span>
		</a>
	{/if}
{/snippet}

{#snippet history()}
	{#each months as { month, timestamp, revisions } (month)}
		<section class="month">
			<h2><time datetime={month}>{formatRevisionMonth(timestamp)}</time></h2>
			<ol>
				{#each revisions as revision (revision.id)}
					<li class={['version', { choosable: canCompare }]}>{@render version(revision)}</li>
				{/each}
			</ol>
		</section>
	{:else}
		<p class="missing">{m.revision_history_empty()}</p>
	{/each}
{/snippet}

{#if canCompare}
	<form action={resolveComparisonFormPath(page)} autocomplete="off">
		<p class="hint">{m.comparison_choose_explanation()}</p>
		<div class="compare">
			<div class="sides" aria-hidden="true">
				<span>{m.comparison_choose_older_short()}</span>
				<span>{m.comparison_choose_newer_short()}</span>
			</div>
			<Button type="submit" class="compare-button">{m.comparison_choose_submit()}</Button>
		</div>
		{#each otherPageVersions as revision (revision.id)}
			<div class="version choosable other-page">
				<div class="choice">
					<VersionRadios
						{revision}
						headRevisionId={page.headRevisionId}
						{selection}
						sides={listSides(revision)}
						onselect={select}
					/>
				</div>
				<p class="text">
					{m.comparison_choose_other_page()}
					<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
				</p>
			</div>
		{/each}
		{@render history()}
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
		--size-version-choice: 3rem;
	}

	.hint {
		margin-block-end: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.compare {
		position: sticky;
		inset-block-start: 0;
		z-index: 1;
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding-block: var(--space-2);
		border-block: var(--border-width-thin) solid var(--color-border);
		border-block-start-color: var(--color-rule);
		background-color: var(--color-background);
	}

	.compare > :global(.compare-button) {
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		font-size: var(--font-size-sm);
	}

	.sides {
		display: grid;
		grid-template-columns: repeat(2, var(--size-version-choice));
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-medium);
		text-align: center;
	}

	.month {
		padding-block-start: var(--space-4);
	}

	h2 {
		padding-block-end: var(--space-1);
		font-size: var(--font-size-md);
	}

	ol {
		padding: 0;
		list-style: none;
	}

	.version {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		grid-template-areas: 'origin changes' 'text text';
		align-items: baseline;
		gap: 0 var(--space-3);
		padding-block: var(--space-1);
		padding-inline-end: var(--space-2);
		border-block-start: var(--border-width-thin) solid var(--color-border);
		font-size: var(--font-size-sm);
		line-height: var(--space-5);
	}

	.choosable {
		grid-template-columns: auto minmax(0, 1fr) auto;
		grid-template-areas: 'choice origin changes' 'choice text text';
	}

	.version:has(:global(input:checked)) {
		background-color: var(--color-surface-muted);
	}

	.version :global(:is(a, input)) {
		scroll-margin-block-start: var(--space-8);
	}

	.choice {
		grid-area: choice;
		align-self: start;
	}

	.origin {
		grid-area: origin;
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-3);
	}

	.date {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
	}

	.day {
		display: inline-block;
	}

	.author {
		min-inline-size: 0;
		color: var(--color-text-muted);
	}

	.author > :global(a) {
		text-decoration: none;
	}

	.text {
		grid-area: text;
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.changes {
		grid-area: changes;
		text-decoration: none;
	}

	:is(.date, .changes):hover,
	.author > :global(a:hover) {
		text-decoration: underline;
	}

	.current {
		margin-inline-end: var(--space-2);
		font-weight: var(--font-weight-semibold);
	}

	.summary {
		display: inline;
		margin-inline-end: var(--space-2);
	}

	.missing {
		color: var(--color-text-muted);
	}

	@media (width >= 48rem) {
		.version {
			grid-template-columns: 7rem 9rem minmax(0, 1fr) auto;
			grid-template-areas: 'date author text changes';
		}

		.choosable {
			grid-template-columns: auto 7rem 9rem minmax(0, 1fr) auto;
			grid-template-areas: 'choice date author text changes';
		}

		.origin {
			display: contents;
		}

		.day {
			min-inline-size: 3.75rem;
		}

		.date {
			grid-area: date;
		}

		.author {
			grid-area: author;
		}

		.other-page > .text {
			grid-column: 2 / -1;
		}
	}

	@media (width < 48rem) {
		form {
			--size-version-choice: 2.5rem;
		}
	}
</style>
