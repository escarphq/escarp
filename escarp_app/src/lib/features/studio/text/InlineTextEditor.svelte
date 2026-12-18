<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Bold from '@lucide/svelte/icons/bold';
	import Code from '@lucide/svelte/icons/code';
	import Italic from '@lucide/svelte/icons/italic';
	import Link from '@lucide/svelte/icons/link';
	import List from '@lucide/svelte/icons/list';
	import ListOrdered from '@lucide/svelte/icons/list-ordered';
	import Subscript from '@lucide/svelte/icons/subscript';
	import Superscript from '@lucide/svelte/icons/superscript';
	import { onMount, tick } from 'svelte';
	import { numberCitedSources } from '#lib/features/documents/citations.ts';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';
	import { listReadingOrder } from '#lib/features/documents/tree.ts';
	import { NODE_ID_ATTRIBUTE } from '../canvas/measure.ts';
	import type { TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import type { StudioIcon } from '../ui/icon.ts';
	import {
		findLinkHref,
		findListKind,
		isMarkActive,
		normalizeLinkHref,
		setLink,
		type ListKind
	} from './commands.ts';
	import type { SimpleMarkName } from './schema.ts';
	import { TextEditor, type TextEditTarget } from './text-editor.svelte.ts';

	interface Props {
		request: TextEditRequest;
		host: HTMLElement;
	}

	const BAR_GAP = 8;
	const BAR_HEIGHT = 34;
	const EDITOR_CLASS = 'studio-text-editor';
	const INVALID_LINK = 'Use an http, https or mailto address.';

	const MARK_BUTTONS: readonly {
		mark: SimpleMarkName;
		label: string;
		icon: StudioIcon;
		key: string;
	}[] = [
		{ mark: 'strong', label: 'Bold', icon: Bold, key: 'B' },
		{ mark: 'emphasis', label: 'Italic', icon: Italic, key: 'I' },
		{ mark: 'code', label: 'Code', icon: Code, key: 'E' },
		{ mark: 'subscript', label: 'Subscript', icon: Subscript, key: ',' },
		{ mark: 'superscript', label: 'Superscript', icon: Superscript, key: '.' }
	];

	const LIST_BUTTONS: readonly { kind: ListKind; label: string; icon: StudioIcon; key: string }[] =
		[
			{ kind: 'bulleted', label: 'Bulleted list', icon: List, key: '8' },
			{ kind: 'numbered', label: 'Numbered list', icon: ListOrdered, key: '7' }
		];

	let { request, host }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	let textEditor = $state.raw<TextEditor | undefined>();
	let bar: HTMLDivElement | undefined = $state();
	let linkField: HTMLInputElement | undefined = $state();
	let linkDraft = $state<string | undefined>();
	let linkInvalid = $state(false);

	const box = $derived(editor.boxes.get(request.id));
	const position = $derived.by(() => {
		if (!box) return undefined;
		const top = editor.toScreen({ x: box.x, y: box.y });
		const above = top.y - BAR_HEIGHT - BAR_GAP;
		const bottom = editor.toScreen({ x: box.x, y: box.y + box.height });
		return {
			x: Math.round(Math.max(top.x, BAR_GAP)),
			y: Math.round(above >= BAR_GAP ? above : bottom.y + BAR_GAP)
		};
	});
	const editorState = $derived(textEditor?.state);

	function modKey(key: string): string {
		return session.apple ? `⌘${key}` : `Ctrl+${key}`;
	}

	function labelCitations() {
		const { document } = editor;
		const numbers = numberCitedSources(document, listReadingOrder(document, editor.tree));
		return (citation: Record<string, unknown>) => {
			const sources = Array.isArray(citation.sources) ? citation.sources : [];
			return sources
				.map((source) => numbers.get(source as string))
				.filter((number) => number !== undefined)
				.join(', ');
		};
	}

	function readTarget(): TextEditTarget | undefined {
		const node = editor.document.nodes[request.id];
		if (node?.type === 'heading') return { kind: 'heading', content: node.content };
		if (node?.type === 'text') return { kind: 'text', blocks: node.blocks };
		return undefined;
	}

	function isInside(target: EventTarget | null): boolean {
		if (!(target instanceof Node)) return false;
		return (bar?.contains(target) ?? false) || (textEditor?.view.dom.contains(target) ?? false);
	}

	function handleFocusOut(event: FocusEvent) {
		if (isInside(event.relatedTarget)) return;
		queueMicrotask(() => {
			if (globalThis.document.hasFocus() && !isInside(globalThis.document.activeElement)) {
				session.finishTextEdit();
			}
		});
	}

	async function openLinkField() {
		if (!textEditor) return;
		linkDraft = findLinkHref(textEditor.state) ?? '';
		linkInvalid = false;
		await tick();
		linkField?.select();
	}

	function closeLinkField() {
		linkDraft = undefined;
		linkInvalid = false;
		textEditor?.view.focus();
	}

	function applyLink() {
		if (!textEditor || linkDraft === undefined) return;
		const href = linkDraft.trim() === '' ? undefined : normalizeLinkHref(linkDraft);
		if (linkDraft.trim() !== '' && href === undefined) {
			linkInvalid = true;
			return;
		}
		textEditor.run(setLink(href));
		closeLinkField();
	}

	function handleLinkKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			event.preventDefault();
			applyLink();
		} else if (event.key === 'Escape') {
			event.preventDefault();
			event.stopPropagation();
			closeLinkField();
		}
	}

	onMount(() => {
		const frame = host.querySelector<HTMLElement>(
			`[${NODE_ID_ATTRIBUTE}="${CSS.escape(request.id)}"]`
		);
		const original = frame?.firstElementChild;
		const target = readTarget();
		if (!frame || !(original instanceof HTMLElement) || !target) {
			session.finishTextEdit();
			return;
		}
		const mount = globalThis.document.createElement(original.tagName);
		mount.className = `${original.className} ${EDITOR_CLASS}`;
		mount.spellcheck = true;
		mount.setAttribute('aria-label', target.kind === 'heading' ? 'Heading text' : 'Text');
		original.after(mount);
		original.style.display = 'none';
		const created = new TextEditor({
			mount,
			target,
			labelCitation: labelCitations(),
			createId: generateUuidV7,
			onChange: () => session.sync.changed(),
			onFinish: () => session.finishTextEdit(),
			onLinkRequest: () => void openLinkField()
		});
		textEditor = created;
		session.attachTextEditor(created);
		mount.addEventListener('focusout', handleFocusOut);
		created.focusAt(request.point);
		return () => {
			mount.removeEventListener('focusout', handleFocusOut);
			created.destroy();
			mount.remove();
			original.style.removeProperty('display');
		};
	});
</script>

{#if textEditor && editorState && position}
	<div
		bind:this={bar}
		class="format-bar"
		role="toolbar"
		aria-label="Text formatting"
		tabindex="-1"
		data-text-format-bar
		style:left="{position.x}px"
		style:top="{position.y}px"
		onfocusout={handleFocusOut}
		onmousedown={(event) => {
			if (event.target !== linkField) event.preventDefault();
		}}
	>
		{#if linkDraft === undefined}
			{#each MARK_BUTTONS as button (button.mark)}
				<IconButton
					label={button.label}
					icon={button.icon}
					size="sm"
					shortcut={modKey(button.key)}
					placement="top"
					pressed={isMarkActive(editorState, textEditor.schema.marks[button.mark])}
					active={isMarkActive(editorState, textEditor.schema.marks[button.mark])}
					onclick={() => textEditor?.toggleMark(button.mark)}
				/>
			{/each}
			<IconButton
				label="Link"
				icon={Link}
				size="sm"
				shortcut={modKey('K')}
				placement="top"
				pressed={findLinkHref(editorState) !== undefined}
				active={findLinkHref(editorState) !== undefined}
				disabled={editorState.selection.empty && findLinkHref(editorState) === undefined}
				reason="Select text to link it."
				onclick={() => void openLinkField()}
			/>
			{#if textEditor.kind === 'text'}
				<span class="divider" aria-hidden="true"></span>
				{#each LIST_BUTTONS as button (button.kind)}
					<IconButton
						label={button.label}
						icon={button.icon}
						size="sm"
						shortcut={modKey(`Shift+${button.key}`)}
						placement="top"
						pressed={findListKind(editorState) === button.kind}
						active={findListKind(editorState) === button.kind}
						onclick={() => textEditor?.toggleList(button.kind)}
					/>
				{/each}
			{/if}
		{:else}
			<input
				bind:this={linkField}
				bind:value={linkDraft}
				class={['link-field', { invalid: linkInvalid }]}
				type="url"
				aria-label="Link address"
				aria-invalid={linkInvalid}
				placeholder="https://"
				title={linkInvalid ? INVALID_LINK : undefined}
				spellcheck="false"
				oninput={() => (linkInvalid = false)}
				onkeydown={handleLinkKeydown}
			/>
			<button type="button" class="link-action" onclick={applyLink}>
				{linkDraft.trim() === '' ? 'Remove' : 'Apply'}
			</button>
		{/if}
	</div>
{/if}

<style>
	.format-bar {
		position: absolute;
		z-index: var(--studio-layer-chrome);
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
		inline-size: 16rem;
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

	:global(.studio-text-editor) {
		outline: none;
		cursor: text;
		pointer-events: auto;
		user-select: text;
		white-space: pre-wrap;
		overflow-wrap: break-word;
		caret-color: var(--studio-accent);
		box-shadow: 0 0 0 1px var(--studio-accent);
	}

	:global(.studio-text-editor .studio-list) {
		display: grid;
		gap: var(--space-1);
		padding-inline-start: var(--space-5);
	}

	:global(.studio-text-editor .studio-citation) {
		color: var(--color-text-muted);
		cursor: default;
	}

	:global(.studio-text-editor .studio-opaque-inline),
	:global(.studio-text-editor .studio-opaque-block) {
		border: 1px dashed var(--studio-border-strong);
		border-radius: var(--studio-radius);
		color: var(--color-text-muted);
		cursor: default;
	}

	:global(.studio-text-editor .studio-opaque-inline) {
		padding-inline: var(--space-1);
	}

	:global(.studio-text-editor .studio-opaque-block) {
		padding: var(--space-2) var(--space-3);
		font-size: var(--font-size-sm);
	}

	:global(.studio-text-editor .ProseMirror-selectednode) {
		outline: 2px solid var(--studio-accent);
	}
</style>
