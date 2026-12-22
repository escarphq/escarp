<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import { resolveReportPath } from '#lib/features/reports/validation.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadRemovedBody, type Comment } from './api.ts';
	import type { CommentBlock } from './body.ts';
	import CommentBody from './CommentBody.svelte';
	import CommentComposer from './CommentComposer.svelte';
	import CommentDialog from './CommentDialog.svelte';
	import { getDiscussion } from './discussion-state.svelte.ts';
	import { describeCommentFailure } from './failures.ts';
	import RemoveCommentDialog from './RemoveCommentDialog.svelte';
	import { deleteComment, restoreComment } from './writes.ts';

	const MODERATE_PERMISSION = 'discussions.moderate';

	interface Props {
		comment: Comment;
		onreply?: () => void;
	}

	let { comment, onreply }: Props = $props();

	const discussion = getDiscussion();
	const session = getAccountSession();
	const access = getConsoleAccess();
	const headerId = $derived(`comment-header-${comment.id}`);

	let element = $state<HTMLElement>();
	let replyButton = $state<HTMLButtonElement>();
	let editing = $state(false);
	let deleting = $state(false);
	let removing = $state(false);
	let restoreFailure = $state<string | null>(null);
	let removedBody = $state.raw<CommentBlock[] | null>(null);
	let removedBodyFailure = $state<string | null>(null);
	let loadingRemovedBody = $state(false);

	const signedIn = $derived(session.status === 'signed-in' && session.account !== null);
	const isOwn = $derived(
		signedIn && comment.author !== null && comment.author.id === session.account?.id
	);
	const canModerate = $derived(
		signedIn && access.status === 'ready' && access.can(MODERATE_PERMISSION)
	);
	const shownRemovedBody = $derived(canModerate ? removedBody : null);
	const isLive = $derived(comment.deleted === null);
	const reportPath = $derived(
		resolveReportPath(
			`${discussion.origin}${resolveDiscussionPath(discussion.address)}#comment-${comment.id}`,
			{ type: 'comment', id: comment.id }
		)
	);

	$effect(() => {
		if (!canModerate) hideRemovedBody();
	});

	function hideRemovedBody() {
		removedBody = null;
		removedBodyFailure = null;
	}

	export function focusReply(): void {
		replyButton?.focus();
	}

	async function focusComment() {
		await tick();
		element?.focus();
	}

	function announce(message: string) {
		discussion.announcement = message;
	}

	async function finishEdit(updated: Comment) {
		discussion.replace(updated);
		editing = false;
		announce(m.discussion_saved());
		await focusComment();
	}

	async function finishDelete() {
		discussion.replace({ ...comment, deleted: 'author', body: null, author: null });
		announce(m.discussion_deleted_notice());
		await focusComment();
	}

	async function finishRemoval(removed: Comment) {
		discussion.replace(removed);
		announce(m.discussion_removed_notice());
		await focusComment();
	}

	async function restore() {
		restoreFailure = null;
		const result = await restoreComment(comment.id);
		if (!result.ok) {
			restoreFailure = result.failure.message;
			return;
		}
		discussion.replace(result.value);
		removedBody = null;
		announce(m.discussion_restored_notice());
		await focusComment();
	}

	async function toggleRemovedBody() {
		if (removedBody || removedBodyFailure) {
			hideRemovedBody();
			return;
		}
		loadingRemovedBody = true;
		const result = await loadRemovedBody(comment.id);
		loadingRemovedBody = false;
		if (!canModerate) return;
		if (!result.ok) removedBodyFailure = describeCommentFailure(result.failure).message;
		else if (result.value.length === 0) removedBodyFailure = m.discussion_error_erased();
		else removedBody = result.value;
	}
</script>

<article
	bind:this={element}
	id="comment-{comment.id}"
	class={{ target: discussion.targetId === comment.id, deleted: !isLive }}
	aria-labelledby={headerId}
	tabindex="-1"
>
	<header id={headerId}>
		{#if comment.author}
			<span class="author"><ProfileLink username={comment.author.username} /></span>
		{:else if isLive}
			<span class="author former">{m.discussion_author_unknown()}</span>
		{/if}
		<a class="time" href="#comment-{comment.id}">
			<time datetime={comment.createdAt}>{formatRevisionTimestamp(comment.createdAt)}</time>
		</a>
		{#if comment.editedAt && isLive}
			<span class="edited">
				<InlineMessage message={(date: string) => m.discussion_edited({ date })}>
					<time datetime={comment.editedAt}>{formatRevisionTimestamp(comment.editedAt)}</time>
				</InlineMessage>
			</span>
		{/if}
	</header>

	{#if editing}
		<CommentComposer
			mode="edit"
			{comment}
			unsentKey="edit-{comment.id}"
			label={m.discussion_edit_label()}
			submitLabel={m.discussion_save()}
			onposted={finishEdit}
			oncancel={() => {
				editing = false;
				void focusComment();
			}}
		/>
	{:else if comment.body}
		<CommentBody blocks={comment.body} />
	{:else if comment.deleted === 'author'}
		<p class="placeholder">{m.discussion_deleted_by_author()}</p>
	{:else if comment.deleted === 'moderator'}
		<p class="placeholder">{m.discussion_removed_by_moderator()}</p>
	{:else}
		<p class="placeholder">{m.discussion_removed()}</p>
	{/if}

	{#if shownRemovedBody}
		<section class="removed-text" aria-label={m.discussion_removed_text_label()}>
			<p class="muted">{m.discussion_removed_text_note()}</p>
			<CommentBody blocks={shownRemovedBody} />
		</section>
	{/if}
	{#if removedBodyFailure}
		<div role="alert">
			<Notice tone="danger" title={m.discussion_removed_text_failed()}>{removedBodyFailure}</Notice>
		</div>
	{/if}
	{#if restoreFailure}
		<div role="alert">
			<Notice tone="danger" title={m.discussion_action_failed()}>{restoreFailure}</Notice>
		</div>
	{/if}

	{#if !editing}
		<ul class="actions" aria-label={m.discussion_actions()}>
			{#if onreply}
				<li>
					<button
						bind:this={replyButton}
						type="button"
						aria-describedby={headerId}
						onclick={onreply}
					>
						{m.discussion_reply()}
					</button>
				</li>
			{/if}
			{#if isOwn && isLive && !comment.unsupported}
				<li>
					<button type="button" aria-describedby={headerId} onclick={() => (editing = true)}>
						{m.discussion_edit()}
					</button>
				</li>
			{/if}
			{#if isOwn && isLive}
				<li>
					<button type="button" aria-describedby={headerId} onclick={() => (deleting = true)}>
						{m.discussion_delete()}
					</button>
				</li>
			{/if}
			{#if isLive}
				<li>
					<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
					<a href={reportPath} aria-describedby={headerId}>{m.discussion_report()}</a>
				</li>
			{/if}
			{#if canModerate && isLive}
				<li>
					<button type="button" aria-describedby={headerId} onclick={() => (removing = true)}>
						{m.discussion_remove()}
					</button>
				</li>
			{/if}
			{#if canModerate && comment.deleted === 'moderator'}
				<li>
					<button type="button" aria-describedby={headerId} onclick={restore}>
						{m.discussion_restore()}
					</button>
				</li>
				<li>
					<button
						type="button"
						aria-describedby={headerId}
						aria-expanded={removedBody !== null || removedBodyFailure !== null}
						aria-busy={loadingRemovedBody}
						onclick={toggleRemovedBody}
					>
						{removedBody ? m.discussion_hide_removed_text() : m.discussion_show_removed_text()}
					</button>
				</li>
			{/if}
		</ul>
	{/if}
</article>

{#if deleting}
	<CommentDialog
		title={m.discussion_delete_title()}
		description={m.discussion_delete_description()}
		confirmLabel={m.discussion_delete_confirm()}
		run={() => deleteComment(comment.id)}
		onsuccess={finishDelete}
		onclose={() => (deleting = false)}
	/>
{/if}
{#if removing}
	<RemoveCommentDialog {comment} onsuccess={finishRemoval} onclose={() => (removing = false)} />
{/if}

<style>
	article {
		position: relative;
		display: grid;
		grid-template-columns: minmax(0, max-content) minmax(0, 1fr);
		gap: var(--space-1) var(--space-5);
		min-inline-size: 0;
		scroll-margin-block-start: calc(var(--size-header) + var(--space-3));
	}

	article > :global(*) {
		grid-column: 1 / -1;
		min-inline-size: 0;
	}

	article:focus-visible {
		outline-offset: var(--space-1);
	}

	article.target::before {
		content: '';
		position: absolute;
		inset-block: 0;
		inset-inline-start: calc(-1 * var(--space-3));
		border-inline-start: var(--border-width-thick) solid var(--color-place);
	}

	header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		column-gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		line-height: var(--space-5);
	}

	.author {
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.author :global(a) {
		text-decoration: none;
	}

	.author :global(a:hover) {
		text-decoration: underline;
	}

	.former {
		color: var(--color-text-muted);
	}

	.time {
		color: inherit;
		text-decoration: none;
	}

	.time:hover {
		color: var(--color-accent);
		text-decoration: underline;
	}

	.edited::before {
		content: '·' / '';
		margin-inline-end: var(--space-1);
	}

	.placeholder {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-style: italic;
	}

	.removed-text {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thin) dashed var(--color-control-border);
	}

	.removed-text p {
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		column-gap: var(--space-4);
		margin: 0;
		padding: 0;
		list-style: none;
		font-size: var(--font-size-meta);
	}

	.actions button,
	.actions a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--space-5);
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		font: inherit;
		text-decoration: none;
		cursor: pointer;
	}

	.actions button:hover,
	.actions a:hover {
		color: var(--color-accent-hover);
		text-decoration: underline;
		text-underline-offset: 0.15em;
	}

	@container thread (width >= 38rem) {
		article > header {
			grid-column: 1;
		}

		article > .actions {
			grid-row: 1;
			grid-column: 2;
		}
	}
</style>
