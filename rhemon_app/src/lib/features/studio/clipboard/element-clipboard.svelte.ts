// SPDX-License-Identifier: AGPL-3.0-only

import { tick } from 'svelte';
import { m } from '#lib/paraglide/messages.js';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { ArticleDocument, AssetId, NodeId } from '#lib/features/documents/types.ts';
import { revealNodes } from '../canvas/view/framing.ts';
import { deleteNodes, isConnector, listInnerConnectors } from '../connectors/connections.ts';
import { resolveElement } from '../elements/registry.ts';
import type { StudioSession } from '../session/studio-session.svelte.ts';
import type { ClipboardContent } from './clipboard-content.ts';
import { CLIPBOARD_TYPE, parseClipboard } from './clipboard-format.ts';
import { copyElements, describeCopyBlocker, type CopiedElements } from './copy-elements.ts';
import { writeWithCopyEvent, type WriteClipboard } from './copy-event.ts';
import { isRedactedSince, pasteElements } from './paste-elements.ts';
import { listNewMedia, omitMedia } from './paste-media.ts';
import { describeAsPlainText } from './plain-text.ts';
import { SharedClipboard } from './shared-clipboard.svelte.ts';

interface Notice {
	text: string;
	document: ArticleDocument;
	selection: readonly NodeId[];
}

type PutOnClipboard = (write: WriteClipboard) => boolean;

function joinNotices(notices: readonly (string | false)[]): string | undefined {
	const texts = notices.filter((notice) => notice !== false);
	return texts.length === 0 ? undefined : texts.join(' ');
}

export class ElementClipboard {
	readonly shared = new SharedClipboard();
	readonly #session: StudioSession;
	#notice = $state.raw<Notice | undefined>();

	constructor(session: StudioSession) {
		this.#session = session;
	}

	get notice(): string | undefined {
		const { store, selection } = this.#session.editor;
		const current =
			this.#notice?.document === store.committedDocument &&
			this.#notice.selection === selection.ids;
		return current ? this.#notice?.text : undefined;
	}

	get busy(): boolean {
		const { crop, editor, interaction, tableEditor } = this.#session;
		return (
			interaction.gesturing ||
			crop.active ||
			tableEditor !== undefined ||
			editor.textEdit !== undefined
		);
	}

	describeCopyBlocker(): string | undefined {
		const { document, readerPreview, selectedIds, tree } = this.#session.editor;
		if (readerPreview) return m.studio_clipboard_reader_preview();
		return describeCopyBlocker(document, tree, selectedIds);
	}

	describeCutBlocker(): string | undefined {
		const { editor } = this.#session;
		const blocker = this.describeCopyBlocker();
		if (blocker !== undefined) return blocker;
		if (!editor.editable) return this.#session.freeLayoutReason();
		const locked = editor.describeSelectionLock();
		if (locked !== undefined) return locked;
		const kept = editor.selectedIds.find((id) => !editor.can(id, 'delete'));
		if (kept === undefined) return undefined;
		return m.studio_clipboard_cut_kept({
			element: resolveElement(editor.document.nodes[kept]).label
		});
	}

	describePasteBlocker(): string | undefined {
		const { editor, finished, publishing } = this.#session;
		if (editor.readerPreview) return m.studio_clipboard_reader_preview_paste();
		if (finished || publishing) return m.studio_clipboard_published();
		return undefined;
	}

	describeSharedPasteBlocker(): string | undefined {
		return (
			this.describePasteBlocker() ??
			(this.shared.payload === undefined ? m.studio_clipboard_nothing_copied() : undefined)
		);
	}

	copy(put: PutOnClipboard = writeWithCopyEvent): boolean {
		const copied = this.#take(this.#session.editor.selectedIds, this.describeCopyBlocker());
		if (!copied) return false;
		this.#put(copied, put, []);
		return true;
	}

	cut(put: PutOnClipboard = writeWithCopyEvent): boolean {
		const { editor } = this.#session;
		const { document, selectedIds, store, tree } = editor;
		const ids = [...selectedIds, ...listInnerConnectors(document, tree, selectedIds)];
		const copied = this.#take(ids, this.describeCutBlocker());
		if (!copied) return false;
		if (copied.leftOutConnectors > 0 || copied.leftOutSources > 0) {
			this.#notify(m.studio_clipboard_cut_incomplete());
			return false;
		}
		const operations = deleteNodes(document, ids);
		const lines = operations.length - ids.length;
		if (!store.commit({ label: m.studio_menu_cut(), operations })) return false;
		editor.selection.clear();
		this.#put(copied, put, [lines > 0 && m.studio_clipboard_cut_lines({ count: lines })]);
		void this.#session.restoreLostFocus();
		return true;
	}

	paste(payload: string | undefined): void {
		const blocker = this.describePasteBlocker();
		if (blocker !== undefined) return this.#notify(blocker);
		if (!payload) return this.#notify(m.studio_clipboard_no_elements());
		const content = parseClipboard(payload);
		if (!content) return this.#notify(m.studio_clipboard_unusable());
		if (isRedactedSince(this.#session.document, content)) {
			return this.#notify(m.studio_clipboard_redacted());
		}
		if (payload !== this.shared.payload) this.shared.share(payload);
		const { document } = this.#session;
		const { store } = this.#session.media;
		const unknown = listNewMedia(document, content).filter(
			(id) => store.find(id)?.kind !== 'available'
		);
		if (unknown.length === 0) this.#insert(content, 0);
		else void this.#insertAfterLookup(content, unknown);
	}

	pasteShared(): void {
		this.paste(this.shared.payload);
	}

	#notify(text: string | undefined) {
		const { store, selection } = this.#session.editor;
		this.#notice =
			text === undefined
				? undefined
				: { text, document: store.committedDocument, selection: selection.ids };
	}

	#take(ids: readonly NodeId[], blocker: string | undefined): CopiedElements | undefined {
		if (blocker !== undefined) {
			this.#notify(blocker);
			return undefined;
		}
		const { boxes, breakpoint, document, stageWidth } = this.#session.editor;
		const copied = copyElements(document, ids, { breakpoint, width: stageWidth, boxes });
		if (copied !== undefined && copied !== 'too-large') return copied;
		this.#notify(copied ? m.studio_clipboard_too_large() : m.studio_clipboard_unsupported());
		return undefined;
	}

	#put(copied: CopiedElements, put: PutOnClipboard, notices: readonly (string | false)[]) {
		const { content, payload, leftOutConnectors, leftOutSources } = copied;
		this.shared.share(payload);
		const text = describeAsPlainText(content);
		const written = put((transfer) => {
			transfer.setData(CLIPBOARD_TYPE, payload);
			if (text !== '') transfer.setData('text/plain', text);
		});
		this.#notify(
			joinNotices([
				...notices,
				!written && m.studio_clipboard_only_studio(),
				leftOutConnectors > 0 && m.studio_clipboard_left_out_connectors(),
				leftOutSources > 0 && m.studio_clipboard_left_out_sources()
			])
		);
	}

	async #insertAfterLookup(content: ClipboardContent, unknown: readonly AssetId[]) {
		const { media } = this.#session;
		this.#notify(m.studio_clipboard_checking_images());
		await media.store.refresh(unknown);
		const blocker =
			this.describePasteBlocker() ?? (this.busy ? m.studio_clipboard_interrupted() : undefined);
		if (blocker !== undefined) return this.#notify(blocker);
		const unusable = unknown.filter((id) => {
			const kind = media.store.find(id)?.kind;
			return kind === 'missing' || kind === 'removed';
		});
		const usable = omitMedia(content, unusable);
		if (usable) this.#insert(usable, unusable.length);
		else this.#notify(m.studio_clipboard_images_unusable());
	}

	#insert(content: ClipboardContent, omittedImages: number) {
		const { editor } = this.#session;
		const after = editor.selectedIds
			.toSorted((a, b) => editor.tree.order.indexOf(a) - editor.tree.order.indexOf(b))
			.at(-1);
		const { transaction, selected, missingSources, convertedHeadings } = pasteElements(
			editor.document,
			content,
			{ container: editor.scope, after },
			generateUuidV7
		);
		if (!editor.store.commit(transaction)) return this.#notify(undefined);
		editor.selection.replace(selected);
		this.#notify(
			joinNotices([
				omittedImages > 0 && m.studio_clipboard_images_left_out(),
				missingSources > 0 && m.studio_clipboard_missing_sources(),
				convertedHeadings > 0 && m.studio_clipboard_headings_converted()
			])
		);
		void this.#session.restoreLostFocus();
		const placed = selected.filter((id) => !isConnector(editor.document.nodes[id]));
		void tick().then(() => requestAnimationFrame(() => revealNodes(editor, placed)));
	}
}
