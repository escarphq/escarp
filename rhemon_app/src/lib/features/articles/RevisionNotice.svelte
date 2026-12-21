<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { History } from '@lucide/svelte';
	import RevertedNote from '#lib/features/comparison/RevertedNote.svelte';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		resolveArticlePath,
		resolveHistoryPath,
		resolveRevisionPath,
		type ArticleAddress
	} from './address.ts';
	import type { RevisionInfo } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';
	import RevisionRestore from './RevisionRestore.svelte';

	interface Props {
		address: ArticleAddress;
		revision: RevisionInfo;
		headRevisionId: string;
	}

	let { address, revision, headRevisionId }: Props = $props();

	const isCurrent = $derived(revision.id === headRevisionId);

	function describePublication(date: string, author: string): string {
		return revision.author
			? m.revision_notice_published_by({ date, author })
			: m.revision_notice_published({ date });
	}
</script>

<section class={['revision-notice', { old: !isCurrent }]} aria-labelledby="revision-notice-title">
	<History class="icon" aria-hidden="true" />
	<div class="body">
		<h2 id="revision-notice-title">
			{isCurrent ? m.revision_notice_current() : m.revision_notice_old()}
		</h2>
		<p>
			<InlineMessage message={describePublication}>
				<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
				{#snippet second()}
					{#if revision.author}
						<ProfileLink username={revision.author.username} />
					{/if}
				{/snippet}
			</InlineMessage>
			{#if !isCurrent}
				{m.revision_notice_differs()}
			{/if}
		</p>
		{#if revision.summaryRedacted}
			<p class="summary">{m.revision_summary_removed()}</p>
		{:else if revision.summary}
			<p class="summary">{m.revision_notice_summary({ summary: revision.summary })}</p>
		{/if}
		{#if revision.redactedAt}
			<p>{m.revision_redacted()}</p>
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
		<p class="links">
			<a href={resolveArticlePath(address)}>
				{isCurrent ? m.revision_notice_read() : m.revision_notice_go_current()}
			</a>
			<a href={resolveHistoryPath(address)}>{m.revision_history()}</a>
			{#if !isCurrent}
				<RevisionRestore {address} {revision} {headRevisionId} />
			{/if}
		</p>
	</div>
</section>

<style>
	.revision-notice {
		display: flex;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border: var(--border-width-thin) solid var(--color-border);
		border-inline-start-width: var(--border-width-thick);
		border-radius: var(--radius-md);
		background-color: var(--color-surface-muted);
		font-size: var(--font-size-sm);
	}

	.old {
		border-color: var(--color-warning);
	}

	.revision-notice :global(.icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin-block-start: calc((1lh - var(--size-icon)) / 2);
		color: var(--color-accent);
	}

	.old :global(.icon) {
		color: var(--color-warning);
	}

	.body {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
	}

	h2 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	p {
		color: var(--color-text-muted);
		line-height: var(--line-height-normal);
	}

	.summary {
		overflow-wrap: anywhere;
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-4);
		margin-block-start: var(--space-1);
	}

	.links a {
		font-weight: var(--font-weight-medium);
	}
</style>
