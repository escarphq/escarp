<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { RevisionPage } from './api.ts';
	import { formatRevisionTimestamp } from './format.ts';

	interface Props {
		slug: string;
		currentRevisionId: string;
		page: RevisionPage;
		isFirstPage: boolean;
	}

	let { slug, currentRevisionId, page, isFirstPage }: Props = $props();

	const direction = $derived(getContentDirection(page.language));
</script>

{#if page.revisions.length === 0}
	<p class="empty">{m.revision_history_empty()}</p>
{:else}
	<ol class="revisions">
		{#each page.revisions as revision (revision.id)}
			<li class="revision">
				<div class="line">
					<a
						href={revision.id === currentRevisionId
							? resolve('/articles/[slug]', { slug })
							: resolve('/articles/[slug]/revisions/[revision]', { slug, revision: revision.id })}
					>
						<time datetime={revision.createdAt}>{formatRevisionTimestamp(revision.createdAt)}</time>
					</a>
					{#if revision.id === currentRevisionId}
						<span class="current">{m.revision_current()}</span>
					{/if}
					{#if revision.author}
						<span class="author">
							<InlineMessage message={(author: string) => m.revision_author({ author })}>
								<ProfileLink username={revision.author.username} />
							</InlineMessage>
						</span>
					{/if}
				</div>
				{#if revision.summary}
					<p class="summary" lang={page.language} dir={direction}>{revision.summary}</p>
				{:else}
					<p class="summary missing">{m.revision_no_summary()}</p>
				{/if}
			</li>
		{/each}
	</ol>
{/if}

{#if !isFirstPage || page.nextCursor}
	<nav class="pagination" aria-label={m.revision_history_pages()}>
		{#if !isFirstPage}
			<a href={resolve('/articles/[slug]/history', { slug })}>{m.revision_newest()}</a>
		{/if}
		{#if page.nextCursor}
			<a
				href={resolve(`/articles/[slug]/history?cursor=${encodeURIComponent(page.nextCursor)}`, {
					slug
				})}
			>
				{m.revision_older()}
			</a>
		{/if}
	</nav>
{/if}

<style>
	.revisions {
		margin: 0;
		padding: 0;
		list-style: none;
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.revision {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.line {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
	}

	.line a {
		font-weight: var(--font-weight-medium);
		font-variant-numeric: tabular-nums;
		text-decoration: none;
	}

	.line a:hover {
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

	.author {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.summary {
		font-size: var(--font-size-sm);
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.missing,
	.empty {
		color: var(--color-text-muted);
	}

	.missing {
		font-style: italic;
	}

	.pagination {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		gap: var(--space-4);
		margin-block-start: var(--space-4);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.pagination a:last-child {
		margin-inline-start: auto;
	}
</style>
