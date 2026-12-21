<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveComparisonPath, resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import ArticleVersionLink from '#lib/features/articles/ArticleVersionLink.svelte';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { toArticleVersion } from '#lib/features/changes/details.ts';
	import { readPlainText } from '#lib/features/discussions/body.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { AccountNotification } from './api.ts';
	import { describeNotification, shortenText } from './wording.ts';

	interface Props {
		notification: AccountNotification;
	}

	let { notification }: Props = $props();

	const sentenceId = $props.id();

	const { article, actor } = $derived(notification);
	const isKnown = $derived(notification.kind !== 'other');
	const revision = $derived(isKnown ? notification.revision : null);
	const comment = $derived(isKnown ? notification.comment : null);
	const excerpt = $derived(comment?.body ? shortenText(readPlainText(comment.body)) : '');
</script>

<div class="entry">
	<p id={sentenceId} class={['sentence', { unread: !notification.read }]}>
		<InlineMessage message={describeNotification(notification)}>
			{#if actor}<ProfileLink username={actor.username} />{/if}
			{#snippet second()}<ArticleVersionLink version={toArticleVersion(article)} />{/snippet}
		</InlineMessage>
	</p>
	<p class="meta">
		{#if !notification.read}
			<span class="mark">{m.notifications_unread()}</span>
		{/if}
		<time datetime={notification.createdAt}>
			{formatRevisionTimestamp(notification.createdAt)}
		</time>
	</p>
	{#if revision}
		{#if revision.summaryRedacted}
			<p class="excerpt missing">{m.revision_summary_removed()}</p>
		{:else if revision.summary}
			<p class="excerpt" lang={article.language} dir={getContentDirection(article.language)}>
				{revision.summary}
			</p>
		{/if}
		<p class="link">
			<a href={resolveComparisonPath(article, { to: revision.id })} aria-describedby={sentenceId}>
				{m.notifications_comparison_link()}
			</a>
		</p>
	{/if}
	{#if comment}
		{#if excerpt}
			<p class="excerpt" dir="auto">{excerpt}</p>
		{/if}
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
		gap: var(--space-1);
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.sentence.unread {
		font-weight: var(--font-weight-semibold);
	}

	.meta {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1) var(--space-3);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.mark {
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-accent);
		border-radius: var(--radius-sm);
		color: var(--color-accent);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-semibold);
	}

	.excerpt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.missing {
		font-style: italic;
	}

	.link {
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}
</style>
