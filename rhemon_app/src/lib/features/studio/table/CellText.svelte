<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import type { TextEditRequest } from '../canvas/canvas-editor.svelte.ts';
	import { TEXT_EDITOR_CLASS } from '../text/session-editor.ts';
	import { readCopiedTable } from './table-clipboard.ts';
	import type { TableEditor } from './table-editor.svelte.ts';
	import { findCellElement } from './table-geometry.ts';
	import { createCellKeys } from './table-keys.ts';
	import { generateUuidV7 } from '#lib/features/documents/ids.ts';

	interface Props {
		table: TableEditor;
		request: TextEditRequest;
		region: HTMLElement;
		returnFocus: () => void;
		onfocusout: (event: FocusEvent) => void;
	}

	let { table, request, region, returnFocus, onfocusout }: Props = $props();

	function pasteTable(data: DataTransfer): boolean {
		const pasted = readCopiedTable(data, {
			createId: generateUuidV7,
			identities: table.text.listIdentities()
		});
		if (!pasted || pasted.cells.length < 2) return false;
		table.paste(pasted);
		return true;
	}

	onMount(() => {
		const original =
			request.elementId === undefined
				? undefined
				: findCellElement(region, request.elementId)?.firstElementChild;
		if (!(original instanceof HTMLElement)) {
			table.text.finish();
			return;
		}
		const mount = document.createElement('div');
		mount.className = `${original.className} ${TEXT_EDITOR_CLASS} studio-cell-editor`;
		original.after(mount);
		original.style.display = 'none';
		const created = table.text.open(request, mount, returnFocus, {
			keys: createCellKeys(table),
			onPaste: pasteTable
		});
		table.textEditor = created;
		mount.addEventListener('focusout', onfocusout);
		if (!created) table.text.finish();
		return () => {
			mount.removeEventListener('focusout', onfocusout);
			const focused = mount.contains(document.activeElement);
			if (table.textEditor === created) table.textEditor = undefined;
			created?.destroy();
			mount.remove();
			original.style.removeProperty('display');
			if (focused) returnFocus();
		};
	});
</script>

<style>
	:global(.studio-text-editor.studio-cell-editor) {
		box-shadow: none;
	}

	:global(:is(td, th):has(> .studio-cell-editor)) {
		cursor: text;
		pointer-events: auto;
	}
</style>
