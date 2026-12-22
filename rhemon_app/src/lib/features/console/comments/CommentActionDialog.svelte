<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import ConsoleActionDialog from '../ConsoleActionDialog.svelte';
	import { describeCommentAction, runCommentAction, type CommentAction } from './actions.ts';
	import type { ModeratedComment } from './api.ts';

	interface Props {
		action: CommentAction;
		comment: ModeratedComment;
		ondone: (message: string) => void;
		onstale: () => void;
		onclose: () => void;
	}

	let { action, comment, ondone, onstale, onclose }: Props = $props();

	let erase = $state(false);

	const text = $derived(describeCommentAction(action, erase));
</script>

{#snippet removalChoice()}
	<fieldset>
		<legend class="visually-hidden">{m.console_comments_remove_choice()}</legend>
		<label>
			<input type="radio" name="removal" checked={!erase} onchange={() => (erase = false)} />
			<span>
				<span class="label">{m.console_comments_remove_keep()}</span>
				<span class="hint">{m.console_comments_remove_keep_hint()}</span>
			</span>
		</label>
		<label>
			<input type="radio" name="removal" checked={erase} onchange={() => (erase = true)} />
			<span>
				<span class="label">{m.console_comments_remove_erase()}</span>
				<span class="hint">{m.console_comments_remove_erase_hint()}</span>
			</span>
		</label>
	</fieldset>
{/snippet}

<ConsoleActionDialog
	title={text.title}
	description={text.description}
	confirmLabel={text.confirmLabel}
	failureTitle={m.console_comments_action_failed()}
	run={() => runCommentAction(action, comment, erase)}
	ondone={() => ondone(text.done)}
	{onstale}
	{onclose}
	fields={action === 'remove' ? removalChoice : undefined}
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
