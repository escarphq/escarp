<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onDestroy, onMount, tick, untrack, type Component } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { resolveDiscussionPath } from '#lib/features/articles/address.ts';
	import { resolveSignInPath } from '#lib/features/auth/return-path.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadComment, type Comment } from './api.ts';
	import { findBodyProblem, writeCommentBody, type CommentBlock } from './body.ts';
	import CommentBody from './CommentBody.svelte';
	import { getDiscussion } from './discussion-state.svelte.ts';
	import { describeBodyProblem, type CommentFailure } from './failures.ts';
	import { SubmissionKey } from './submission-key.ts';
	import { createComment, editComment } from './writes.ts';

	interface EditorFieldHandle {
		focus: () => void;
	}

	type EditorFieldComponent = Component<
		{
			label: string;
			initial: readonly CommentBlock[];
			onchange: (blocks: CommentBlock[]) => void;
			onsubmit: () => void;
		},
		{ focus: () => void }
	>;

	interface Props {
		mode: 'new' | 'reply' | 'edit';
		unsentKey: string;
		label: string;
		submitLabel: string;
		parentId?: string | null;
		comment?: Comment;
		onposted: (comment: Comment) => void;
		oncancel?: () => void;
	}

	let {
		mode,
		unsentKey,
		label,
		submitLabel,
		parentId = null,
		comment,
		onposted,
		oncancel
	}: Props = $props();

	const discussion = getDiscussion();
	const submissionKey = new SubmissionKey();
	const start = untrack(() => ({ mode, comment }));
	const initial = start.comment?.body ?? [];
	const originalBody = JSON.stringify(writeCommentBody(initial));
	const returnPath = resolveDiscussionPath(discussion.address);

	let EditorField = $state.raw<EditorFieldComponent>();
	let field = $state<EditorFieldHandle>();
	let open = $state(start.mode !== 'new');
	let loadFailed = $state(false);
	let blocks = $state.raw<CommentBlock[]>([...initial]);
	let version = $state(start.comment?.version ?? 0);
	let sending = $state(false);
	let failure = $state.raw<CommentFailure | null>(null);
	let current = $state.raw<Comment | null>(null);
	let toggle = $state<HTMLElement>();

	const unsent = $derived(
		mode === 'edit'
			? JSON.stringify(writeCommentBody(blocks)) !== originalBody
			: findBodyProblem(blocks) !== 'empty'
	);

	$effect(() => discussion.setUnsent(unsentKey, open && unsent));

	onMount(() => {
		if (open) void openEditor();
	});

	onDestroy(() => discussion.setUnsent(unsentKey, false));

	async function openEditor() {
		loadFailed = false;
		open = true;
		try {
			EditorField ??= (await import('./CommentEditorField.svelte')).default as EditorFieldComponent;
		} catch {
			loadFailed = true;
			return;
		}
		await tick();
		field?.focus();
	}

	function close() {
		blocks = [];
		failure = null;
		current = null;
		open = false;
		void tick().then(() => toggle?.focus());
	}

	function cancel() {
		if (unsent && !confirm(m.discussion_discard_confirm())) return;
		if (mode === 'new') close();
		else oncancel?.();
	}

	async function handleFailure(problem: CommentFailure) {
		failure = problem;
		if (problem.kind === 'conflict' && comment) {
			const reloaded = await loadComment(comment.id);
			if (reloaded.ok) {
				current = reloaded.value;
				version = reloaded.value.version;
				discussion.replace(reloaded.value);
			}
		} else if (problem.kind === 'parent-deleted' && parentId) {
			const parent = await loadComment(parentId);
			if (parent.ok) discussion.replace(parent.value);
		}
	}

	async function submit() {
		if (sending) return;
		const problem = findBodyProblem(blocks);
		if (problem) {
			failure = { kind: 'message', message: describeBodyProblem(problem) };
			return;
		}
		sending = true;
		failure = null;
		const result =
			mode === 'edit' && comment
				? await editComment({ id: comment.id, version, body: blocks })
				: await createComment({
						article: discussion.reference,
						id: submissionKey.issue(JSON.stringify(writeCommentBody(blocks))),
						parentId,
						body: blocks
					});
		sending = false;
		if (!result.ok) {
			await handleFailure(result.failure);
			return;
		}
		submissionKey.reset();
		discussion.setUnsent(unsentKey, false);
		if (mode === 'new') close();
		onposted(result.value);
	}
</script>

{#if !open}
	<button bind:this={toggle} type="button" class="prompt" onclick={openEditor}>
		{label}
	</button>
{:else}
	<form
		class={['composer', mode]}
		method="post"
		novalidate
		aria-busy={sending}
		onsubmit={(event) => {
			event.preventDefault();
			void submit();
		}}
	>
		{#if loadFailed}
			<div role="alert">
				<Notice tone="danger" title={m.discussion_editor_failed()}>
					<button type="button" class="link-button" onclick={openEditor}>
						{m.common_try_again()}
					</button>
				</Notice>
			</div>
		{:else if EditorField}
			<EditorField
				bind:this={field}
				{label}
				{initial}
				onchange={(next) => {
					blocks = next;
					if (failure?.kind === 'message') failure = null;
				}}
				onsubmit={() => void submit()}
			/>
		{:else}
			<p class="loading" role="status">{m.discussion_editor_loading()}</p>
		{/if}

		{#if failure}
			<div role="alert">
				<Notice tone="danger" title={m.discussion_not_sent()}>
					{failure.message}
					{#if failure.kind === 'session-ended'}
						<InlineMessage message={(link: string) => m.discussion_session_ended_action({ link })}>
							<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
							<a href={resolveSignInPath(returnPath)} target="_blank" rel="noopener">
								{m.discussion_sign_in_new_tab()}
							</a>
						</InlineMessage>
					{/if}
				</Notice>
			</div>
		{/if}

		{#if current}
			<section class="current" aria-labelledby="{unsentKey}-current">
				<h3 id="{unsentKey}-current">{m.discussion_conflict_current()}</h3>
				{#if current.body}
					<CommentBody blocks={current.body} />
				{:else}
					<p>{m.discussion_conflict_deleted()}</p>
				{/if}
			</section>
		{/if}

		<div class="actions">
			<Button type="submit" variant="primary" pending={sending} disabled={!EditorField}>
				{sending ? m.common_sending() : submitLabel}
			</Button>
			<Button variant="quiet" onclick={cancel}>{m.discussion_cancel()}</Button>
		</div>
	</form>
{/if}

<style>
	.prompt {
		justify-self: start;
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: var(--color-surface);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		cursor: pointer;
	}

	.prompt:hover {
		background-color: var(--color-surface-muted);
	}

	.composer {
		--size-control: var(--size-control-sm);

		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-2);
		font-size: var(--font-size-sm);
	}

	.loading {
		color: var(--color-text-muted);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.current {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-3);
		border-inline-start: var(--border-width-thick) solid var(--color-control-border);
	}

	h3 {
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	.link-button {
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		font: inherit;
		text-decoration: underline;
		cursor: pointer;
	}
</style>
