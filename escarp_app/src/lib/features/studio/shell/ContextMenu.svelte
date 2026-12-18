<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getStudioSession, type ContextMenuRequest } from '../session/studio-session.svelte.ts';
	import MenuList from '../ui/MenuList.svelte';
	import { separator, type MenuEntry } from '../ui/menu.ts';
	import { CLIPBOARD_REASON, commandEntry } from './menus.ts';

	interface Props {
		request: ContextMenuRequest;
	}

	let { request }: Props = $props();

	const session = getStudioSession();

	const entries = $derived.by((): MenuEntry[] => {
		const entry = (id: string, label?: string) => commandEntry(session, id, { label });
		const paste: MenuEntry = {
			kind: 'action',
			id: 'paste',
			label: 'Paste',
			disabled: true,
			reason: CLIPBOARD_REASON,
			run: () => {}
		};
		if (request.targetId === undefined) {
			return [
				paste,
				separator('canvas-1'),
				entry('select-all'),
				separator('canvas-2'),
				entry('zoom-to-fit'),
				entry('zoom-actual-size'),
				separator('canvas-3'),
				entry('toggle-rulers'),
				entry('toggle-dot-grid')
			];
		}
		return [
			entry('delete'),
			paste,
			separator('element-1'),
			entry('layer-front'),
			entry('layer-forward'),
			entry('layer-backward'),
			entry('layer-back'),
			separator('element-2'),
			entry('panel-layers', 'Show in layers')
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
	label="Context menu"
	x={request.x}
	y={request.y}
	alignRight={request.x}
	onclose={() => session.closeContextMenu()}
/>
