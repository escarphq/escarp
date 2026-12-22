<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick, untrack } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveDiscussionPath, type ArticleAddress } from '#lib/features/articles/address.ts';
	import HistoryPagination from '#lib/features/articles/HistoryPagination.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadComment, type Comment, type DiscussionPage, type Thread } from './api.ts';
	import CommentComposer from './CommentComposer.svelte';
	import CommentItem from './CommentItem.svelte';
	import { DiscussionState, setDiscussion } from './discussion-state.svelte.ts';
	import { describeCommentFailure } from './failures.ts';
	import { readLinkedCommentId } from './permalink.ts';
	import ThreadView from './ThreadView.svelte';

	interface Props {
		page: DiscussionPage;
		address: ArticleAddress;
		reference: string;
		origin: string;
		isFirstPage: boolean;
		onthreadsready?: (threads: readonly Thread[]) => void;
	}

	let { page, address, reference, origin, isFirstPage, onthreadsready }: Props = $props();

	const discussion = setDiscussion(
		new DiscussionState(
			untrack(() => ({
				threads: page.threads,
				address,
				reference,
				origin,
				isFirstPage
			}))
		)
	);
	const session = getAccountSession();
	const access = getConsoleAccess();
	const headingId = $props.id();

	let linkedFailure = $state<string | null>(null);

	const firstPagePath = $derived(resolveDiscussionPath(address));
	const accountId = $derived(session.status === 'signed-in' ? (session.account?.id ?? null) : null);

	$effect(() => {
		if (accountId) void access.ensure(accountId);
	});

	beforeNavigate((navigation) => {
		if (navigation.shallow || !discussion.hasUnsentText) return;
		const target = navigation.to?.url;
		const samePage =
			target && target.pathname === location.pathname && target.search === location.search;
		if (samePage) return;
		if (navigation.type === 'leave') navigation.cancel();
		else if (!confirm(m.discussion_leave_unsent())) navigation.cancel();
	});

	function isOnPage(commentId: string): boolean {
		return discussion.threads.some(
			(thread) =>
				thread.comment.id === commentId || thread.replies.some((reply) => reply.id === commentId)
		);
	}

	async function showLinkedComment(comment: Comment, articleId: string | null) {
		if (articleId !== null && comment.articleId !== articleId) {
			linkedFailure = m.discussion_linked_other_article();
			return;
		}
		discussion.linked = comment;
		await tick();
		const element = document.getElementById(`comment-${comment.id}`);
		element?.scrollIntoView({ block: 'center' });
		element?.focus({ preventScroll: true });
	}

	async function resolveLinkedComment() {
		const commentId = readLinkedCommentId(location.hash);
		discussion.targetId = commentId;
		discussion.linked = null;
		linkedFailure = null;
		if (commentId === null || isOnPage(commentId)) return;
		const result = await loadComment(commentId);
		if (readLinkedCommentId(location.hash) !== commentId) return;
		if (result.ok) await showLinkedComment(result.value, page.articleId);
		else linkedFailure = describeCommentFailure(result.failure).message;
	}

	onMount(() => {
		onthreadsready?.(discussion.threads);
		void resolveLinkedComment();
		const followHash = () => void resolveLinkedComment();
		window.addEventListener('hashchange', followHash);
		return () => window.removeEventListener('hashchange', followHash);
	});
</script>

<div class="discussion">
	<p class="visually-hidden" role="status">{discussion.announcement}</p>

	{#if discussion.linked || linkedFailure}
		<section class="linked" aria-labelledby="{headingId}-linked">
			<h2 id="{headingId}-linked">{m.discussion_linked_title()}</h2>
			{#if linkedFailure}
				<Notice tone="danger" title={m.discussion_linked_failed()}>{linkedFailure}</Notice>
			{:else if discussion.linked}
				<p class="note">
					<InlineMessage message={(link: string) => m.discussion_linked_note({ link })}>
						<a href={firstPagePath}>{m.discussion_newest()}</a>
					</InlineMessage>
				</p>
				<CommentItem comment={discussion.linked} />
			{/if}
		</section>
	{/if}

	{#if session.status !== 'unknown'}
		<section class="write" aria-labelledby="{headingId}-write">
			<h2 id="{headingId}-write" class="visually-hidden">{m.discussion_write_title()}</h2>
			{#if session.status === 'signed-in'}
				<CommentComposer
					mode="new"
					unsentKey="new"
					label={m.discussion_write_label()}
					submitLabel={m.discussion_write_send()}
					onposted={(comment: Comment) => {
						discussion.announcement = m.discussion_posted();
						if (discussion.isFirstPage) {
							discussion.addTopLevel(comment);
							void tick().then(() => document.getElementById(`comment-${comment.id}`)?.focus());
						}
					}}
				/>
				{#if !discussion.isFirstPage}
					<p class="note">
						<InlineMessage message={(link: string) => m.discussion_posted_elsewhere({ link })}>
							<a href={firstPagePath}>{m.discussion_newest()}</a>
						</InlineMessage>
					</p>
				{/if}
			{:else if session.status === 'signed-out'}
				<p class="note">
					<InlineMessage message={(link: string) => m.discussion_signed_out({ link })}>
						<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
						<a href={resolveSignInPath(firstPagePath)}>{m.account_sign_in()}</a>
					</InlineMessage>
				</p>
			{/if}
		</section>
	{/if}

	<section class="comments" aria-labelledby="{headingId}-comments">
		<h2 id="{headingId}-comments" class="visually-hidden">{m.discussion_comments_title()}</h2>
		{#if discussion.threads.length === 0}
			<p class="note empty">{m.discussion_empty()}</p>
		{:else}
			<ol>
				{#each discussion.threads as thread (thread.comment.id)}
					<li><ThreadView {thread} /></li>
				{/each}
			</ol>
		{/if}

		{#if !isFirstPage || page.nextCursor}
			<HistoryPagination label={m.discussion_pages()}>
				{#if !isFirstPage}
					<a href={firstPagePath}>{m.discussion_newest()}</a>
				{/if}
				{#if page.nextCursor}
					<a href={resolveDiscussionPath(address, page.nextCursor)}>{m.discussion_older()}</a>
				{/if}
			</HistoryPagination>
		{/if}
	</section>
</div>

<style>
	.discussion {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	section {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
	}

	h2 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	.note {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.linked,
	.empty {
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-rule);
	}

	ol {
		display: grid;
		gap: var(--space-5);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	li:first-child {
		border-block-start-color: var(--color-rule);
	}
</style>
