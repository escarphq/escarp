<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveComparisonPath, resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import ArticleVersionLink from '#lib/features/articles/ArticleVersionLink.svelte';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { toArticleVersion } from '#lib/features/changes/details.ts';
	import { readPlainText } from '#lib/features/discussions/body.ts';
	import { shortenText } from '#lib/features/discussions/excerpt.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { AccountNotification } from './api.ts';
	import { describeNotification } from './wording.ts';

	interface Props {
		notification: AccountNotification;
	}

	let { notification }: Props = $props();

	const MAX_EXCERPT_CHARACTERS = 200;

	const sentenceId = $props.id();

	const { article, actor } = $derived(notification);
	const isKnown = $derived(notification.kind !== 'other');
	const revision = $derived(isKnown ? notification.revision : null);
	const comment = $derived(isKnown ? notification.comment : null);
	const excerpt = $derived(
		comment?.body ? shortenText(readPlainText(comment.body), MAX_EXCERPT_CHARACTERS) : ''
	);
</script>

<div class="entry">
	<p id={sentenceId} class={['sentence', { unread: !notification.read }]}>
		<InlineMessage message={describeNotification(notification)}>
			{#if actor}<ProfileLink username={actor.username} kind={actor.kind} />{/if}
			{#snippet second()}<ArticleVersionLink version={toArticleVersion(article)} />{/snippet}
		</InlineMessage>
	</p>
	<p class="meta">
		<time datetime={notification.createdAt}>
			{formatRevisionTimestamp(notification.createdAt)}
		</time>
		{#if !notification.read}
			<span class="mark">{m.notifications_unread()}</span>
		{/if}
	</p>
	{#if revision?.summaryRedacted}
		<p class="excerpt missing">{m.revision_summary_removed()}</p>
	{:else if revision?.summary}
		<p class="excerpt" lang={article.language} dir={getContentDirection(article.language)}>
			{revision.summary}
		</p>
	{:else if excerpt}
		<p class="excerpt" dir="auto">{excerpt}</p>
	{/if}
	{#if revision}
		<p class="link">
			<a href={resolveComparisonPath(article, { to: revision.id })} aria-describedby={sentenceId}>
				{m.notifications_comparison_link()}
			</a>
		</p>
	{/if}
	{#if comment}
		<p class="link">
			<!-- eslint-disable svelte/no-navigation-without-resolve -->
			<a
				href={`${resolveDiscussionPath(article)}#comment-${comment.id}`}
				aria-describedby={sentenceId}
			>
				{m.notifications_comment_link()}
			</a>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
		</p>
	{/if}
</div>

<style>
	.entry {
		display: grid;
		grid-template-columns: minmax(0, 1fr) max-content;
		column-gap: var(--space-4);
		align-items: baseline;
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.sentence,
	.excerpt {
		grid-column: 1 / -1;
		min-inline-size: 0;
	}

	.sentence.unread {
		font-weight: var(--font-weight-semibold);
	}

	.entry :global(a) {
		text-decoration: none;
	}

	.entry :global(a:hover) {
		text-decoration: underline;
	}

	.meta {
		grid-row: 3;
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.mark {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}

	.excerpt {
		max-inline-size: var(--measure-reading);
		color: var(--color-text-muted);
	}

	.missing {
		font-style: italic;
	}

	.link {
		grid-row: 3;
		grid-column: 2;
		font-size: var(--font-size-meta);
	}

	@container notifications (width >= 56rem) {
		.entry {
			grid-template-columns: 13rem minmax(0, 1fr) max-content;
		}

		.meta {
			grid-row: 1 / span 2;
			grid-column: 1;
			display: block;
		}

		.mark {
			display: block;
		}

		.sentence,
		.excerpt {
			grid-column: 2;
		}

		.link {
			grid-row: 1;
			grid-column: 3;
		}
	}
</style>
