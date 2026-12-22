<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { loadReplies, type Comment, type Thread } from './api.ts';
	import CommentComposer from './CommentComposer.svelte';
	import CommentItem from './CommentItem.svelte';
	import { getDiscussion } from './discussion-state.svelte.ts';
	import { describeCommentFailure } from './failures.ts';

	interface CommentItemHandle {
		focusReply: () => void;
	}

	interface Props {
		thread: Thread;
	}

	let { thread }: Props = $props();

	const discussion = getDiscussion();
	const session = getAccountSession();

	let replying = $state(false);
	let opening = $state<CommentItemHandle>();
	let loadingReplies = $state(false);
	let repliesFailure = $state<string | null>(null);

	const hiddenReplies = $derived(Math.max(thread.replyCount - thread.replies.length, 0));
	const canReply = $derived(session.status === 'signed-in' && thread.comment.deleted === null);

	async function loadMoreReplies() {
		if (loadingReplies) return;
		loadingReplies = true;
		repliesFailure = null;
		const result = await loadReplies(thread.comment.id, thread.repliesNextCursor);
		loadingReplies = false;
		if (result.ok) discussion.appendReplies(thread.comment.id, result.value);
		else repliesFailure = describeCommentFailure(result.failure).message;
	}

	async function finishReply(reply: Comment) {
		discussion.addReply(reply);
		replying = false;
		discussion.announcement = m.discussion_reply_posted();
		await tick();
		document.getElementById(`comment-${reply.id}`)?.focus();
	}

	async function closeReply() {
		replying = false;
		await tick();
		opening?.focusReply();
	}
</script>

<div class="thread">
	<CommentItem
		bind:this={opening}
		comment={thread.comment}
		onreply={canReply && !replying ? () => (replying = true) : undefined}
	/>

	{#if thread.replies.length > 0}
		<ol class="replies" aria-label={m.discussion_replies_label()}>
			{#each thread.replies as reply (reply.id)}
				<li><CommentItem comment={reply} /></li>
			{/each}
		</ol>
	{/if}

	{#if thread.repliesNextCursor !== null || repliesFailure}
		<div class="more">
			{#if repliesFailure}
				<div role="alert">
					<Notice tone="danger" title={m.discussion_replies_failed()}>{repliesFailure}</Notice>
				</div>
			{/if}
			<Button variant="quiet" class="load" pending={loadingReplies} onclick={loadMoreReplies}>
				{m.discussion_replies_more({ count: hiddenReplies })}
			</Button>
		</div>
	{/if}

	{#if canReply && replying}
		<div class="reply">
			<CommentComposer
				mode="reply"
				parentId={thread.comment.id}
				unsentKey="reply-{thread.comment.id}"
				label={m.discussion_reply_label()}
				submitLabel={m.discussion_reply_send()}
				onposted={finishReply}
				oncancel={closeReply}
			/>
		</div>
	{/if}
</div>

<style>
	.thread {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
		container: thread / inline-size;
	}

	.replies {
		display: grid;
		gap: var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.replies,
	.more,
	.reply {
		margin-inline-start: var(--space-1);
		padding-inline-start: var(--space-5);
		border-inline-start: var(--border-width-thin) solid var(--color-border);
	}

	.more {
		display: grid;
		justify-items: start;
		gap: var(--space-2);
	}

	.more :global(.load) {
		min-block-size: var(--space-5);
		padding-inline: 0;
		border-inline-width: 0;
		color: var(--color-accent);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-regular);
	}

	.more :global(.load:hover) {
		background-color: transparent;
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}

	@media (width < 48rem) {
		.replies,
		.more,
		.reply {
			margin-inline-start: 0;
			padding-inline-start: var(--space-4);
		}
	}
</style>
