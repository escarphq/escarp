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

	interface Props {
		thread: Thread;
	}

	let { thread }: Props = $props();

	const discussion = getDiscussion();
	const session = getAccountSession();

	let replying = $state(false);
	let replyButton = $state<HTMLButtonElement>();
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
		replyButton?.focus();
	}
</script>

<CommentItem comment={thread.comment} />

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
		<Button pending={loadingReplies} onclick={loadMoreReplies}>
			{m.discussion_replies_more({ count: hiddenReplies })}
		</Button>
	</div>
{/if}

{#if canReply}
	<div class="reply">
		{#if replying}
			<CommentComposer
				mode="reply"
				parentId={thread.comment.id}
				unsentKey="reply-{thread.comment.id}"
				label={m.discussion_reply_label()}
				submitLabel={m.discussion_reply_send()}
				onposted={finishReply}
				oncancel={closeReply}
			/>
		{:else}
			<button
				bind:this={replyButton}
				type="button"
				class="reply-button"
				aria-describedby="comment-header-{thread.comment.id}"
				onclick={() => (replying = true)}
			>
				{m.discussion_reply()}
			</button>
		{/if}
	</div>
{/if}

<style>
	.replies {
		display: grid;
		margin: 0;
		margin-inline-start: var(--space-4);
		padding: 0;
		padding-inline-start: var(--space-4);
		border-inline-start: var(--border-width-thick) solid var(--color-border);
		list-style: none;
	}

	.more,
	.reply {
		margin-inline-start: var(--space-4);
		padding-inline-start: var(--space-4);
	}

	.more {
		display: grid;
		justify-items: start;
		gap: var(--space-2);
	}

	.reply-button {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		font: inherit;
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: underline;
		text-underline-offset: 0.15em;
		cursor: pointer;
	}
</style>
