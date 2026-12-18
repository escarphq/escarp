<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import FileText from '@lucide/svelte/icons/file-text';
	import { UNTITLED } from '../session/document-info.ts';
	import { describeDocumentStatus } from '../session/document-status.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const TITLE_REASON = 'The title contains formatting. Edit it in the heading.';

	const session = getStudioSession();

	let draft = $state<string | undefined>();

	const status = $derived(describeDocumentStatus(session.dirty, session.article.revision));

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
	<span class="kind" {@attach tooltip({ label: 'Document type', detail: 'Article' })}>
		<FileText class="studio-icon" aria-hidden="true" />
		<span class="visually-hidden">Article</span>
	</span>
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
		class={['status', status.tone]}
		role="status"
		{@attach tooltip({ label: status.label, detail: status.detail })}
	>
		<status.icon class="studio-icon" aria-hidden="true" />
		{status.label}
	</span>
</div>

<style>
	.document-title {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-2);
		min-inline-size: 0;
	}

	.kind {
		display: inline-grid;
		flex: none;
		place-items: center;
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
		font-size: var(--studio-font-size-title);
		font-weight: var(--font-weight-semibold);
		text-overflow: ellipsis;
		outline: none;
	}

	.title:not([readonly]):hover {
		background-color: var(--studio-hover);
	}

	.title:not([readonly]):focus {
		border-color: var(--studio-accent);
		background-color: var(--studio-field);
	}

	.status {
		display: inline-flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-2);
		padding-inline: var(--studio-gap-2);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		white-space: nowrap;
	}

	.status :global(.studio-icon) {
		inline-size: var(--studio-icon-size-xs);
		block-size: var(--studio-icon-size-xs);
	}

	.attention {
		color: var(--studio-text-muted);
	}

	.attention :global(.studio-icon) {
		color: var(--studio-warning);
	}
</style>
