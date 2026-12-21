<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { Comment } from './api.ts';
	import CommentDialog from './CommentDialog.svelte';
	import { removeComment } from './writes.ts';

	interface Props {
		comment: Comment;
		onsuccess: (comment: Comment) => void;
		onclose: () => void;
	}

	let { comment, onsuccess, onclose }: Props = $props();

	let erase = $state(false);
</script>

{#snippet options()}
	<fieldset>
		<legend class="visually-hidden">{m.discussion_remove_choice()}</legend>
		<label>
			<input type="radio" name="removal" checked={!erase} onchange={() => (erase = false)} />
			<span>
				<span class="label">{m.discussion_remove_keep()}</span>
				<span class="hint">{m.discussion_remove_keep_hint()}</span>
			</span>
		</label>
		<label>
			<input type="radio" name="removal" checked={erase} onchange={() => (erase = true)} />
			<span>
				<span class="label">{m.discussion_remove_erase()}</span>
				<span class="hint">{m.discussion_remove_erase_hint()}</span>
			</span>
		</label>
	</fieldset>
{/snippet}

<CommentDialog
	title={m.discussion_remove_title()}
	description={m.discussion_remove_description()}
	confirmLabel={erase ? m.discussion_remove_erase_confirm() : m.discussion_remove_confirm()}
	run={() => removeComment(comment.id, erase)}
	onsuccess={(removed: Comment | null) => removed && onsuccess(removed)}
	{onclose}
	{options}
/>

<style>
	fieldset {
		display: grid;
		gap: var(--space-3);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	label {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
	}

	input {
		flex: none;
		margin-block-start: var(--space-1);
	}

	label span {
		display: grid;
		overflow-wrap: anywhere;
	}

	.label {
		font-weight: var(--font-weight-medium);
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
