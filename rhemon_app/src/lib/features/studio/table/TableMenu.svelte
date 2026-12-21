<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { MenuEntry } from '../ui/menu.ts';
	import MenuList from '../ui/MenuList.svelte';

	interface Props {
		entries: readonly MenuEntry[];
		label: string;
		x: number;
		y: number;
		focusFirst?: boolean;
		onclose: () => void;
	}

	let { entries, label, x, y, focusFirst = false, onclose }: Props = $props();

	let element: HTMLElement | undefined = $state();

	const OPEN_TRIGGER = '[aria-haspopup][aria-expanded="true"]';

	function closeOutside({ target }: PointerEvent) {
		if (!(target instanceof Element)) return;
		if (!element?.contains(target) && !target.closest(OPEN_TRIGGER)) onclose();
	}
</script>

<svelte:window onpointerdowncapture={closeOutside} onblur={onclose} />

<div bind:this={element} class="table-menu" data-table-editor>
	<MenuList {entries} {label} {x} {y} alignRight={x} {focusFirst} {onclose} />
</div>

<style>
	.table-menu {
		display: contents;
	}
</style>
