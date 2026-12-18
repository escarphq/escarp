<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { UNTITLED } from '../session/document-info.ts';
	import { SAVE_REASON } from '../session/studio-commands.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const TITLE_REASON = 'The title contains formatting. Edit it in the heading.';

	const session = getStudioSession();

	let draft = $state<string | undefined>();

	function commit() {
		if (draft === undefined) return;
		session.renameTitle(draft);
		draft = undefined;
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			(event.currentTarget as HTMLInputElement).blur();
		} else if (event.key === 'Escape') {
			draft = undefined;
			(event.currentTarget as HTMLInputElement).blur();
		}
	}
</script>

<div class="document-title">
	<span class="kind">Article</span>
	<span class="slash" aria-hidden="true">/</span>
	<input
		class="title"
		aria-label="Document title"
		value={draft ?? (session.title.text || UNTITLED)}
		readonly={!session.title.editable}
		spellcheck="false"
		{@attach tooltip(session.title.editable ? 'Rename' : { label: 'Title', detail: TITLE_REASON })}
		oninput={(event) => (draft = event.currentTarget.value)}
		onblur={commit}
		onkeydown={handleKeydown}
	/>
	<span
		class={['status', { dirty: session.dirty }]}
		{@attach tooltip({
			label: session.dirty ? 'Unsaved changes' : 'No changes',
			detail: SAVE_REASON
		})}
	>
		<span class="dot" aria-hidden="true"></span>
		{session.dirty ? 'Unsaved changes' : 'Sample document'}
	</span>
</div>

<style>
	.document-title {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
	}

	.kind,
	.slash {
		flex: none;
		color: var(--studio-text-subtle);
	}

	.title {
		field-sizing: content;
		min-inline-size: 3rem;
		max-inline-size: 22rem;
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background: none;
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		outline: none;
	}

	.title:not([readonly]):hover {
		border-color: var(--studio-border-strong);
	}

	.title:not([readonly]):focus {
		border-color: var(--studio-accent);
		background-color: var(--studio-raised);
	}

	.status {
		display: inline-flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		white-space: nowrap;
	}

	.dot {
		inline-size: 0.375rem;
		block-size: 0.375rem;
		border-radius: var(--radius-full);
		background-color: var(--studio-text-subtle);
	}

	.dirty {
		color: var(--studio-text-muted);
	}

	.dirty .dot {
		background-color: var(--studio-warning);
	}
</style>
