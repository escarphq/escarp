<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getStudioSession, type ContextMenuRequest } from '../session/studio-session.svelte.ts';
	import MenuList from '../ui/MenuList.svelte';
	import { separator, type MenuEntry } from '../ui/menu.ts';
	import {
		commandEntry,
		createStylePresetMenu,
		listClipboardEntries,
		listGroupEntries,
		listLayerEntries,
		listLayerMoveEntries
	} from './menus.ts';

	interface Props {
		request: ContextMenuRequest;
	}

	let { request }: Props = $props();

	const session = getStudioSession();

	const entries = $derived.by((): MenuEntry[] => {
		const entry = (id: string, label?: string) => commandEntry(session, id, { label });
		if (request.targetId === undefined) {
			return [
				entry('paste'),
				separator('canvas-1'),
				entry('select-all'),
				separator('canvas-2'),
				entry('zoom-to-fit'),
				entry('zoom-actual-size'),
				separator('canvas-3'),
				entry('toggle-rulers'),
				entry('toggle-dot-grid'),
				commandEntry(session, 'toggle-grid', { checked: session.editor.gridSnapping }),
				entry('clear-guides')
			];
		}
		return [
			...listClipboardEntries(session),
			entry('copy-style'),
			entry('paste-style'),
			createStylePresetMenu(session),
			entry('crop-image'),
			entry('duplicate'),
			entry('duplicate-section'),
			separator('element-1'),
			entry('layer-front'),
			entry('layer-forward'),
			entry('layer-backward'),
			entry('layer-back'),
			...listLayerMoveEntries(session),
			separator('element-2'),
			...listLayerEntries(session),
			...listGroupEntries(session),
			entry('connect'),
			separator('element-3'),
			entry('zoom-to-selection'),
			{ ...entry('panel-layers', m.studio_context_show_in_layers()), checked: undefined },
			separator('element-4'),
			entry('delete')
		];
	});

	function handleWindowPointerDown(event: PointerEvent) {
		const target = event.target;
		if (target instanceof Element && target.closest('[role="menu"]')) return;
		session.closeContextMenu();
	}
</script>

<svelte:window onpointerdown={handleWindowPointerDown} onblur={() => session.closeContextMenu()} />

<MenuList
	{entries}
	label={request.targetId === undefined
		? m.studio_checks_subject_canvas()
		: m.studio_context_selection()}
	x={request.x}
	y={request.y}
	alignRight={request.x}
	onclose={() => session.closeContextMenu()}
/>
