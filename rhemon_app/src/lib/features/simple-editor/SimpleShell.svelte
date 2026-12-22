<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import '#lib/features/studio/studio.css';
	import './editor.css';
	import Plus from '@lucide/svelte/icons/plus';
	import { untrack, type Component } from 'svelte';
	import DeleteMediaDialog from '#lib/features/studio/media/view/DeleteMediaDialog.svelte';
	import ReleaseDialog from '#lib/features/studio/media/view/ReleaseDialog.svelte';
	import { getStudioSession } from '#lib/features/studio/session/studio-session.svelte.ts';
	import DraftDecisionDialog from '#lib/features/studio/shell/DraftDecisionDialog.svelte';
	import PublishDialog from '#lib/features/studio/shell/PublishDialog.svelte';
	import RedactionNoticeDialog from '#lib/features/studio/shell/RedactionNoticeDialog.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import CitationDialog from './CitationDialog.svelte';
	import EditorBar from './EditorBar.svelte';
	import EditorOutline from './EditorOutline.svelte';
	import EditorPreview from './EditorPreview.svelte';
	import FactsRow from './FactsRow.svelte';
	import FigureRow from './FigureRow.svelte';
	import HeadingRow from './HeadingRow.svelte';
	import ImageDialog from './ImageDialog.svelte';
	import LinkDialog from './LinkDialog.svelte';
	import UneditableRow from './UneditableRow.svelte';
	import type { BlockKind, BlockRow } from './outline.ts';
	import RedactedRow from './RedactedRow.svelte';
	import RemoveSourceDialog from './RemoveSourceDialog.svelte';
	import { setSimpleEditor, SimpleEditor } from './simple-editor.svelte.ts';
	import SourceDialog from './SourceDialog.svelte';
	import SourceList from './SourceList.svelte';
	import StatusBanner from './StatusBanner.svelte';
	import TextRow from './TextRow.svelte';

	const BLOCK_ROWS: Readonly<Record<BlockKind, Component<{ row: BlockRow }>>> = {
		text: TextRow,
		figure: FigureRow,
		facts: FactsRow,
		redacted: RedactedRow
	};
	const EDITING_AREAS = '.simple-field.editing, [data-editor-bar], dialog';
	const OWN_HISTORY_FIELDS = 'input, textarea, select';
	const OPEN_DIALOG = 'dialog[open]';
	const TOOLBAR_KEY = 'F10';

	const session = getStudioSession();
	const simple = setSimpleEditor(new SimpleEditor(session));

	let bar: { focusToolbar: () => void } | undefined = $state();
	let readerView = $state(false);

	const dialog = $derived(simple.dialog);
	const translated = $derived(
		session.sync.target.kind === 'new' && session.sync.target.translationSource
	);

	$effect.pre(() => {
		void session.formulas.examine(session.document);
		return () => session.formulas.stop();
	});

	$effect(() => {
		if (session.openMediaId === undefined) return;
		untrack(() => {
			if (!simple.dialog) simple.requestImage();
		});
	});

	function isEditingArea(target: EventTarget | null): boolean {
		return target instanceof Element && target.closest(EDITING_AREAS) !== null;
	}

	function handleFocusOut({ relatedTarget }: FocusEvent) {
		const request = session.editor.textEdit;
		if (!request || isEditingArea(relatedTarget)) return;
		setTimeout(() => {
			if (session.editor.textEdit !== request || !document.hasFocus()) return;
			if (document.querySelector(OPEN_DIALOG) || isEditingArea(document.activeElement)) return;
			session.finishTextEdit();
		});
	}

	function handleShortcut(event: KeyboardEvent) {
		if (event.isComposing || document.querySelector(OPEN_DIALOG)) return;
		const action = findShortcut(event);
		if (!action) return;
		event.preventDefault();
		event.stopPropagation();
		action();
	}

	function findShortcut(event: KeyboardEvent): (() => void) | undefined {
		const { key, altKey, shiftKey, target } = event;
		if (altKey) return key === TOOLBAR_KEY ? () => bar?.focusToolbar() : undefined;
		if (!event.ctrlKey && !event.metaKey) return undefined;
		const pressed = key.toLowerCase();
		if (pressed === 's' && !shiftKey) return save;
		if (simple.previewing) return undefined;
		if (target instanceof Element && target.matches(OWN_HISTORY_FIELDS)) return undefined;
		if (pressed === 'y' || (pressed === 'z' && shiftKey)) return () => simple.redo();
		return pressed === 'z' ? () => simple.undo() : undefined;
	}

	function save() {
		if (session.commands.get('save')?.isAvailable()) session.commands.run('save');
	}
</script>

<svelte:window onkeydowncapture={handleShortcut} />

<div class="studio simple-controls shell" onfocusout={handleFocusOut}>
	<EditorBar bind:this={bar} bind:readerView />
	<main id="main-content" tabindex="-1">
		<h1 class="visually-hidden">
			{session.article ? m.simple_shell_heading_edit() : m.simple_shell_heading_new()}
		</h1>
		{#if simple.previewing}
			<StatusBanner />
			<EditorPreview {readerView} />
		{:else}
			<div class="workspace">
				<div class="margin"><EditorOutline /></div>
				<div class="sheet">
					<StatusBanner />
					{#if simple.designed}
						<p class="note">{m.simple_designed_note()}</p>
					{/if}
					{#if translated}
						<p class="note">{m.simple_translation_note()}</p>
					{/if}
					<div
						bind:this={simple.surface}
						class="surface"
						role="group"
						aria-label={m.simple_surface_label()}
						tabindex="-1"
						onkeydowncapture={(event) => simple.handleEditorKeydown(event)}
					>
						<div class="rows">
							{#each simple.rows as row (row.key)}
								{#if row.kind === 'heading'}
									<HeadingRow {row} />
								{:else if row.kind === 'uneditable'}
									<UneditableRow {row} />
								{:else}
									{@const Row = BLOCK_ROWS[row.kind]}
									<Row {row} />
								{/if}
							{/each}
						</div>
						<button
							type="button"
							class="simple-action add"
							onclick={() => void simple.appendText()}
						>
							<Plus class="studio-icon" aria-hidden="true" />{m.simple_add_text()}
						</button>
						<SourceList />
					</div>
				</div>
			</div>
		{/if}
	</main>
	<p class="visually-hidden" aria-live="polite">{simple.announcement}</p>

	{#if simple.textEditor && simple.textEditor.linkDraft !== undefined}
		<LinkDialog textEditor={simple.textEditor} />
	{/if}
	{#if dialog?.kind === 'citation'}
		<CitationDialog />
	{:else if dialog?.kind === 'source'}
		<SourceDialog sourceId={dialog.sourceId} />
	{:else if dialog?.kind === 'remove-source'}
		<RemoveSourceDialog sourceId={dialog.sourceId} />
	{:else if dialog}
		<ImageDialog />
	{/if}
	{#if session.publishOpen}
		<PublishDialog />
	{/if}
	{#each session.mediaDialog ? [session.mediaDialog] : [] as request (request)}
		{@const MediaDialog = request.kind === 'release' ? ReleaseDialog : DeleteMediaDialog}
		<MediaDialog mediaId={request.mediaId} onclose={() => session.closeMediaDialog(request)} />
	{/each}
	{#if session.redactionNoticeOpen}
		<RedactionNoticeDialog />
	{/if}
	{#if session.draftDecisionOpen && session.sync.pause}
		<DraftDecisionDialog pause={session.sync.pause} />
	{/if}
</div>

<style>
	.shell {
		min-block-size: 100dvh;
	}

	main {
		max-inline-size: var(--width-content);
		margin-inline: auto;
		padding: var(--space-4) var(--space-4) var(--space-7);
	}

	main:focus,
	.surface {
		outline: none;
	}

	.workspace {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
	}

	.margin {
		display: none;
	}

	.sheet {
		max-inline-size: calc(var(--measure-reading) + var(--size-control-sm) + var(--space-2));
		font-size: var(--font-size-md);
	}

	.note {
		max-inline-size: var(--measure-reading);
		margin-block-end: var(--space-4);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.surface {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		justify-items: start;
		gap: var(--space-4);
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-reading);
	}

	.rows {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
		inline-size: 100%;
	}

	@media (width >= 48rem) {
		main {
			padding: var(--space-5) var(--space-5) var(--space-8);
		}

		.sheet {
			--row-content-width: calc(100% - var(--size-control-sm) - var(--space-2));
		}
	}

	@media (width >= 67rem) {
		.workspace {
			grid-template-columns: var(--size-margin-column) minmax(0, 1fr);
			column-gap: var(--gap-margin-column);
		}

		.margin {
			position: sticky;
			inset-block-start: 7.5rem;
			display: block;
			align-self: start;
			max-block-size: calc(100dvh - 9rem);
			margin-inline-start: calc(-1 * var(--space-3));
			padding-inline-start: var(--space-3);
			overflow-y: auto;
		}
	}
</style>
