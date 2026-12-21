<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import {
		resolveArticlePath,
		resolveRevisionPath,
		type ArticleAddress
	} from '#lib/features/articles/address.ts';
	import type { RevisionInfo } from '#lib/features/articles/api.ts';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import HistoryEntryLine from '#lib/features/articles/HistoryEntryLine.svelte';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { m } from '#lib/paraglide/messages.js';
	import RevertedNote from './RevertedNote.svelte';

	interface Props {
		label: string;
		address: ArticleAddress;
		revision: RevisionInfo;
		isCurrent: boolean;
	}

	let { label, address, revision, isCurrent }: Props = $props();
</script>

<section class="version" aria-label={label}>
	<h2>{label}</h2>
	<HistoryEntryLine author={revision.author}>
		<a
			class="date"
			href={isCurrent ? resolveArticlePath(address) : resolveRevisionPath(address, revision.id)}
		>
			<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
		</a>
		{#if isCurrent}
			<span class="current">{m.revision_current()}</span>
		{/if}
	</HistoryEntryLine>
	{#if revision.summaryRedacted}
		<p class="missing">{m.revision_summary_removed()}</p>
	{:else if revision.summary}
		<p lang={address.language} dir={getContentDirection(address.language)}>{revision.summary}</p>
	{:else if !revision.restoredFrom && !revision.revertedRevisionId}
		<p class="missing">{m.revision_no_summary()}</p>
	{/if}
	{#if revision.restoredFrom}
		<p>
			<a href={resolveRevisionPath(address, revision.restoredFrom.revisionId)}>
				{m.revision_restored_from({
					date: formatRevisionTimestamp(revision.restoredFrom.createdAt)
				})}
			</a>
		</p>
	{/if}
	{#if revision.revertedRevisionId}
		<p><RevertedNote {address} revertedRevisionId={revision.revertedRevisionId} /></p>
	{/if}
	{#if revision.redactedAt}
		<p class="missing">{m.revision_redacted()}</p>
	{/if}
</section>

<style>
	.version {
		display: grid;
		align-content: start;
		gap: var(--space-1);
		min-inline-size: 0;
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-radius: var(--radius-md);
	}

	h2 {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.date {
		font-weight: var(--font-weight-medium);
	}

	.current {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-accent);
		border-radius: var(--radius-sm);
		color: var(--color-accent);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-semibold);
	}

	p {
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.missing {
		color: var(--color-text-muted);
		font-style: italic;
	}
</style>
