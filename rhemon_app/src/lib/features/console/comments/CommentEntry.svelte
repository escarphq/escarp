<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import { resolveArticlePath, resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import ArticleTitle from '../protection/ArticleTitle.svelte';
	import StateMark from '../StateMark.svelte';
	import type { CommentAction } from './actions.ts';
	import type { ModeratedComment } from './api.ts';
	import {
		canEraseComment,
		canRestoreComment,
		canShowRemovedText,
		describeCommentDeletion,
		describeCommentState
	} from './labels.ts';
	import RemovedCommentText from './RemovedCommentText.svelte';

	interface Props {
		comment: ModeratedComment;
		onauthor: () => void;
		onaction: (action: CommentAction) => void;
	}

	let { comment, onauthor, onaction }: Props = $props();

	const deletion = $derived(describeCommentDeletion(comment));
	const target = $derived({
		username: comment.author.username,
		time: formatRecordTime(comment.createdAt)
	});
</script>

<article
	class="comment"
	aria-label={m.console_comments_entry({ username: comment.author.username })}
>
	<div class="heading">
		<span class="author"><ProfileLink username={comment.author.username} /></span>
		<StateMark
			label={describeCommentState(comment.state)}
			emphasized={comment.state !== 'visible'}
		/>
		{#if comment.parentId !== null}
			<StateMark label={m.console_comments_reply()} />
		{/if}
	</div>
	<p class="article">
		{#if comment.article.titleRedacted}
			<a href={resolveArticlePath(comment.article)}>{m.console_comments_title_removed()}</a>
		{:else}
			<a href={resolveArticlePath(comment.article)}>
				<ArticleTitle title={comment.article.title} language={comment.article.language} />
			</a>
		{/if}
	</p>
	{#if comment.excerpt !== null}
		<p class="excerpt" dir="auto">
			{comment.excerpt}{#if comment.excerptTruncated}<span aria-hidden="true">…</span>{/if}
		</p>
	{/if}
	<dl>
		<div>
			<dt>{m.console_comments_written()}</dt>
			<dd><time datetime={comment.createdAt}>{formatRecordTime(comment.createdAt)}</time></dd>
		</div>
		{#if comment.editedAt}
			<div>
				<dt>{m.console_comments_edited()}</dt>
				<dd><time datetime={comment.editedAt}>{formatRecordTime(comment.editedAt)}</time></dd>
			</div>
		{/if}
		{#if deletion}
			<div>
				<dt>{deletion}</dt>
				<dd>
					{#if comment.deletedAt}
						<time datetime={comment.deletedAt}>{formatRecordTime(comment.deletedAt)}</time>
					{:else}
						{m.console_comments_time_unknown()}
					{/if}
				</dd>
			</div>
		{/if}
	</dl>
	{#if canShowRemovedText(comment)}
		<RemovedCommentText commentId={comment.id} />
	{/if}
	<div class="actions">
		<!-- eslint-disable svelte/no-navigation-without-resolve -->
		<a href={`${resolveDiscussionPath(comment.article)}#comment-${comment.id}`}>
			{m.console_comments_open()}
		</a>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		<Button variant="quiet" onclick={onauthor}>
			{m.console_comments_by_author({ username: comment.author.username })}
		</Button>
		{#if comment.state === 'visible'}
			<Button
				aria-label={m.console_comments_remove_named(target)}
				onclick={() => onaction('remove')}
			>
				{m.console_comments_remove()}
			</Button>
		{/if}
		{#if canRestoreComment(comment)}
			<Button
				aria-label={m.console_comments_restore_named(target)}
				onclick={() => onaction('restore')}
			>
				{m.console_comments_restore()}
			</Button>
		{/if}
		{#if canEraseComment(comment)}
			<Button aria-label={m.console_comments_erase_named(target)} onclick={() => onaction('erase')}>
				{m.console_comments_erase()}
			</Button>
		{/if}
	</div>
</article>

<style>
	.comment {
		display: grid;
		gap: var(--space-2);
		overflow-wrap: anywhere;
	}

	.comment > :global(*) {
		min-inline-size: 0;
	}

	.heading,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-3);
	}

	.author {
		font-weight: var(--font-weight-medium);
	}

	.excerpt {
		max-inline-size: var(--measure-reading);
	}

	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}

	.actions {
		font-size: var(--font-size-sm);
	}
</style>
