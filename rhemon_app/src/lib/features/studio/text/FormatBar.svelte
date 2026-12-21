<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Bold from '@lucide/svelte/icons/bold';
	import BookMarked from '@lucide/svelte/icons/book-marked';
	import Code from '@lucide/svelte/icons/code';
	import Italic from '@lucide/svelte/icons/italic';
	import Link from '@lucide/svelte/icons/link';
	import List from '@lucide/svelte/icons/list';
	import ListOrdered from '@lucide/svelte/icons/list-ordered';
	import Quote from '@lucide/svelte/icons/quote';
	import Sigma from '@lucide/svelte/icons/sigma';
	import Subscript from '@lucide/svelte/icons/subscript';
	import Superscript from '@lucide/svelte/icons/superscript';
	import type { Attachment } from 'svelte/attachments';
	import InlineFormulaEditor from '../formulas/InlineFormulaEditor.svelte';
	import type { MathDraft } from '../formulas/math-draft.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import type { StudioIcon } from '../ui/icon.ts';
	import { findSelectedCitation } from './citation-marks.ts';
	import {
		findLinkHref,
		findListKind,
		isMarkActive,
		isQuoteSelected,
		normalizeLinkHref,
		setLink,
		toggleList,
		toggleQuote,
		type ListKind
	} from './commands.ts';
	import type { SimpleMarkName } from './schema.ts';
	import type { TextEditor } from './text-editor.svelte.ts';

	interface Props {
		textEditor: TextEditor;
		apple: boolean;
		element?: HTMLElement;
		onfocusout: (event: FocusEvent) => void;
	}

	const INVALID_LINK = m.studio_format_invalid_link();

	const MARK_BUTTONS: readonly {
		mark: SimpleMarkName;
		label: string;
		icon: StudioIcon;
		key: string;
	}[] = [
		{ mark: 'strong', label: m.studio_format_bold(), icon: Bold, key: 'B' },
		{ mark: 'emphasis', label: m.studio_format_italic(), icon: Italic, key: 'I' },
		{ mark: 'code', label: m.studio_format_code(), icon: Code, key: 'E' },
		{ mark: 'subscript', label: m.studio_format_subscript(), icon: Subscript, key: ',' },
		{ mark: 'superscript', label: m.studio_format_superscript(), icon: Superscript, key: '.' }
	];

	const LIST_BUTTONS: readonly { kind: ListKind; label: string; icon: StudioIcon; key: string }[] =
		[
			{ kind: 'bulleted', label: m.studio_format_bulleted(), icon: List, key: '8' },
			{ kind: 'numbered', label: m.studio_format_numbered(), icon: ListOrdered, key: '7' }
		];

	let { textEditor, apple, element = $bindable(), onfocusout }: Props = $props();

	const session = getStudioSession();

	let linkInvalid = $state(false);

	const editorState = $derived(textEditor.state);
	const citing = $derived(findSelectedCitation(editorState) !== undefined);
	const mathAnchor = $derived(
		textEditor.mathDraft && textEditor.view.coordsAtPos(editorState.selection.from)
	);

	const selectText: Attachment<HTMLInputElement> = (field) => field.select();

	function modKey(key: string): string {
		return apple ? `⌘${key}` : `${m.studio_key_ctrl()}+${key}`;
	}

	function altKey(key: string): string {
		return apple ? `⌥${key}` : `${m.studio_key_alt()}+${key}`;
	}

	function isField(target: EventTarget | null): boolean {
		return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
	}

	function applyLink() {
		const { linkDraft } = textEditor;
		if (linkDraft === undefined) return;
		const href = linkDraft.trim() === '' ? undefined : normalizeLinkHref(linkDraft);
		if (linkDraft.trim() !== '' && href === undefined) {
			linkInvalid = true;
			return;
		}
		textEditor.run(setLink(href));
		textEditor.closeLink();
	}

	function handleLinkKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			applyLink();
		} else if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			linkInvalid = false;
			textEditor.closeLink();
		}
	}
</script>

<div
	bind:this={element}
	class="format-bar"
	role="toolbar"
	aria-label={m.studio_format_label()}
	tabindex="-1"
	data-text-format-bar
	{onfocusout}
	onmousedown={(event) => {
		if (!isField(event.target)) event.preventDefault();
	}}
>
	{#if textEditor.linkDraft === undefined}
		{#each MARK_BUTTONS as button (button.mark)}
			<IconButton
				label={button.label}
				icon={button.icon}
				size="sm"
				shortcut={modKey(button.key)}
				placement="top"
				pressed={isMarkActive(editorState, textEditor.schema.marks[button.mark])}
				active={isMarkActive(editorState, textEditor.schema.marks[button.mark])}
				onclick={() => textEditor.toggleMark(button.mark)}
			/>
		{/each}
		<IconButton
			label={m.studio_format_link()}
			icon={Link}
			size="sm"
			shortcut={modKey('K')}
			placement="top"
			pressed={findLinkHref(editorState) !== undefined}
			active={findLinkHref(editorState) !== undefined}
			disabled={editorState.selection.empty && findLinkHref(editorState) === undefined}
			reason={m.studio_format_link_reason()}
			onclick={() => textEditor.requestLink()}
		/>
		<IconButton
			label={m.studio_format_formula()}
			icon={Sigma}
			size="sm"
			shortcut={altKey('=')}
			placement="top"
			pressed={textEditor.mathDraft !== undefined}
			active={textEditor.mathDraft !== undefined}
			onclick={() => textEditor.requestMath()}
		/>
		<IconButton
			label={citing ? m.simple_citation_edit_title() : m.studio_command_insert_citation()}
			icon={BookMarked}
			size="sm"
			shortcut={session.commands.shortcut('insert-citation')}
			placement="top"
			pressed={citing}
			active={citing}
			onclick={() => session.sources.openCitation()}
		/>
		{#if textEditor.kind === 'text'}
			<span class="divider" aria-hidden="true"></span>
			{#each LIST_BUTTONS as button (button.kind)}
				<IconButton
					label={button.label}
					icon={button.icon}
					size="sm"
					shortcut={modKey(`${m.studio_key_shift()}+${button.key}`)}
					placement="top"
					pressed={findListKind(editorState) === button.kind}
					active={findListKind(editorState) === button.kind}
					disabled={!toggleList(button.kind)(editorState)}
					reason={m.studio_format_list_reason()}
					onclick={() => textEditor.toggleList(button.kind)}
				/>
			{/each}
			<IconButton
				label={m.studio_format_quote()}
				icon={Quote}
				size="sm"
				shortcut={modKey(`${m.studio_key_shift()}+9`)}
				placement="top"
				pressed={isQuoteSelected(editorState)}
				active={isQuoteSelected(editorState)}
				disabled={!toggleQuote(editorState)}
				reason={m.studio_format_quote_reason()}
				onclick={() => textEditor.toggleQuote()}
			/>
		{/if}
	{:else}
		<input
			{@attach selectText}
			bind:value={textEditor.linkDraft}
			class={['link-field', { invalid: linkInvalid }]}
			type="url"
			aria-label={m.studio_format_link_address()}
			aria-invalid={linkInvalid}
			placeholder="https://"
			title={linkInvalid ? INVALID_LINK : undefined}
			spellcheck="false"
			oninput={() => (linkInvalid = false)}
			onkeydown={handleLinkKeydown}
		/>
		<button type="button" class="link-action" onclick={applyLink}>
			{textEditor.linkDraft.trim() === '' ? m.studio_format_remove() : m.studio_format_apply()}
		</button>
	{/if}
	{#if textEditor.mathDraft && mathAnchor}
		<InlineFormulaEditor
			draft={textEditor.mathDraft}
			existing={textEditor.editsExistingMath}
			anchor={mathAnchor}
			onchange={(draft: MathDraft) => textEditor.changeMath(draft)}
			onapply={() => textEditor.applyMath()}
			oncancel={() => textEditor.closeMath()}
		/>
	{/if}
</div>

<style>
	.format-bar {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-1);
		padding: var(--studio-gap-2);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow:
			0 0 0 1px var(--studio-border),
			var(--studio-shadow-menu);
	}

	.divider {
		inline-size: 1px;
		block-size: var(--studio-control-height-sm);
		margin-inline: var(--studio-gap-2);
		background-color: var(--studio-border);
	}

	.link-field {
		flex: 1;
		inline-size: 16rem;
		min-inline-size: 0;
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-3);
		border: 0;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	.link-field:focus {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	.link-field.invalid {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	.link-action {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-4);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		color: var(--studio-text);
		font-weight: var(--font-weight-semibold);
	}
</style>
