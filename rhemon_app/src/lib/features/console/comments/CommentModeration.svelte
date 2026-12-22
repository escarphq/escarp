<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import ConsolePanel from '../ConsolePanel.svelte';
	import CursorListView from '../CursorListView.svelte';
	import { FilteredList } from '../filtered-list.svelte.ts';
	import type { CommentAction } from './actions.ts';
	import { loadModeratedComments, type CommentFilter, type ModeratedComment } from './api.ts';
	import CommentActionDialog from './CommentActionDialog.svelte';
	import CommentEntry from './CommentEntry.svelte';
	import CommentFilters from './CommentFilters.svelte';
	import { describeCommentListFailure } from './failures.ts';

	const comments = new FilteredList<ModeratedComment, CommentFilter>(
		{ article: null, state: null, author: null },
		loadModeratedComments
	);

	let pending = $state.raw<{ action: CommentAction; comment: ModeratedComment } | null>(null);
	let announcement = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();

	onMount(() => void comments.list.reload());

	async function finish(message: string) {
		pending = null;
		announcement = message;
		await tick();
		heading?.focus();
		await comments.list.reload();
	}
</script>

<ConsolePanel
	title={m.console_comments_title()}
	description={m.console_comments_description()}
	bind:heading
>
	<StatusMessage message={announcement} />
	<CommentFilters {comments} />
	<CursorListView
		list={comments.list}
		label={m.console_comments_list()}
		failureTitle={m.console_comments_load_failed()}
		empty={comments.filtered ? m.console_comments_none_filtered() : m.console_comments_none()}
		describeFailure={describeCommentListFailure}
	>
		{#snippet entry(comment: ModeratedComment)}
			<CommentEntry
				{comment}
				onauthor={() => comments.apply({ author: comment.author })}
				onaction={(action: CommentAction) => {
					announcement = null;
					pending = { action, comment };
				}}
			/>
		{/snippet}
	</CursorListView>
</ConsolePanel>

{#if pending}
	<CommentActionDialog
		action={pending.action}
		comment={pending.comment}
		ondone={(message: string) => void finish(message)}
		onstale={() => void comments.list.reload()}
		onclose={() => (pending = null)}
	/>
{/if}
