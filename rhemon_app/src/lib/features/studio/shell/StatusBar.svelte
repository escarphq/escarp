<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import { describeHeightProblem } from '../canvas/breakpoints.ts';
	import { describeDocumentLimitProblem } from '../core/document-limits.ts';
	import type { DrawingToolId } from '../drawing/drawing.svelte.ts';
	import { resolveElement } from '../elements/registry.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import { findTool } from '../session/tools.ts';
	import IconButton from '../ui/IconButton.svelte';
	import MenuList from '../ui/MenuList.svelte';
	import { commandEntry } from './menus.ts';
	import { separator } from '../ui/menu.ts';
	import ChecksButton from './ChecksButton.svelte';

	const session = getStudioSession();
	const { editor, drawing } = session;

	const PERCENT = 100;
	const DRAWING_HINTS: Readonly<Record<DrawingToolId, string>> = {
		pencil: 'Drag to draw. Press Esc to stop drawing.',
		pen: 'Click to add points, drag to curve. Click the first point to close, press Enter to finish.'
	};
	const EDIT_PATH_HINT =
		'Drag points and handles. Click the path to add a point. Press Esc to finish.';

	const selectionText = $derived.by(() => {
		const ids = editor.selectedIds;
		if (ids.length === 0) return 'No selection';
		if (ids.length > 1) return `${ids.length} elements selected`;
		const node = editor.document.nodes[ids[0]];
		const box = editor.boxes.get(ids[0]);
		const label = node ? resolveElement(node).label : 'Element';
		if (!box) return label;
		return `${label} · ${Math.round(box.width)} × ${Math.round(box.height)} at ${Math.round(box.x)}, ${Math.round(box.y)}`;
	});

	const hint = $derived.by(() => {
		if (editor.readerPreview)
			return { text: 'Reader preview. Editing is paused.', informative: true };
		if (editor.textEdit) {
			return {
				text: session.textNotice ?? 'Editing text. Press Esc to finish.',
				informative: true
			};
		}
		if (session.textNotice) return { text: session.textNotice, informative: true };
		if (session.uploadNotice) return { text: session.uploadNotice, informative: true };
		const { heightProblem, limitProblem } = editor.store;
		if (limitProblem) {
			return { text: describeDocumentLimitProblem(limitProblem), informative: true };
		}
		if (heightProblem) return { text: describeHeightProblem(heightProblem), informative: true };
		if (drawing.notice) return { text: drawing.notice, informative: true };
		if (drawing.editPath) return { text: EDIT_PATH_HINT, informative: true };
		const tool = findTool(session.tool);
		if (tool.drawing) return { text: DRAWING_HINTS[tool.drawing], informative: true };
		if (tool.shape) {
			return {
				text: `Click on the canvas to place a ${tool.label.toLowerCase()}.`,
				informative: true
			};
		}
		if (session.tool === 'hand') return { text: 'Drag to move the canvas.', informative: true };
		if (!editor.editable) return { text: session.freeLayoutReason(), informative: true };
		if (editor.scoped) {
			return { text: 'Editing inside a group. Press Esc to leave it.', informative: true };
		}
		return {
			text: 'Shift-click to add to the selection. Space and drag to pan.',
			informative: false
		};
	});

	const dimensions = $derived.by(() => {
		const label = BREAKPOINT_LABELS[editor.breakpoint];
		const layout = editor.articleLayout;
		if (layout) return `${label} · ${layout.width} × ${editor.articleHeight ?? layout.height}`;
		return `${label} · ${editor.stageWidth} px · Flow`;
	});

	let zoomAnchor = $state<{ x: number; bottom: number; alignRight: number } | undefined>();

	const zoomEntries = $derived([
		commandEntry(session, 'zoom-in'),
		commandEntry(session, 'zoom-out'),
		separator('zoom-1'),
		commandEntry(session, 'zoom-to-fit'),
		commandEntry(session, 'zoom-to-selection'),
		commandEntry(session, 'zoom-actual-size')
	]);
</script>

<footer class="status-bar">
	<span class="item selection">{selectionText}</span>
	<span class={['item', 'hint', { informative: hint.informative }]} role="status">{hint.text}</span>
	<div class="trailing">
		<ChecksButton />
		<span class="item">{dimensions}</span>
		<div class="zoom">
			<IconButton
				icon={Minus}
				label="Zoom out"
				size="sm"
				placement="top"
				shortcut={session.commands.shortcut('zoom-out')}
				onclick={() => session.commands.run('zoom-out')}
			/>
			<button
				type="button"
				class="zoom-value"
				aria-haspopup="menu"
				aria-expanded={zoomAnchor !== undefined}
				aria-label="Zoom options"
				onclick={(event) => {
					const rect = event.currentTarget.getBoundingClientRect();
					zoomAnchor = zoomAnchor
						? undefined
						: { x: rect.left, bottom: rect.top - 4, alignRight: rect.right };
				}}
			>
				{Math.round(editor.viewport.zoom * PERCENT)}%
			</button>
			<IconButton
				icon={Plus}
				label="Zoom in"
				size="sm"
				placement="top"
				shortcut={session.commands.shortcut('zoom-in')}
				onclick={() => session.commands.run('zoom-in')}
			/>
		</div>
	</div>
</footer>

{#if zoomAnchor}
	<MenuList
		entries={zoomEntries}
		label="Zoom"
		x={zoomAnchor.x}
		y={zoomAnchor.bottom}
		alignBottom={zoomAnchor.bottom}
		alignRight={zoomAnchor.alignRight}
		focusFirst
		onclose={() => (zoomAnchor = undefined)}
	/>
{/if}

<style>
	.status-bar {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-6);
		block-size: var(--studio-statusbar-height);
		padding-inline: var(--studio-gap-4) var(--studio-gap-2);
		border-block-start: 1px solid var(--studio-border);
		background-color: var(--studio-chrome);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		white-space: nowrap;
	}

	.item {
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.selection {
		flex: none;
		color: var(--studio-text);
	}

	.hint {
		flex: 1;
		min-inline-size: 0;
		color: var(--studio-text-subtle);
	}

	.hint.informative {
		color: var(--studio-text-muted);
	}

	.trailing {
		display: flex;
		flex: none;
		align-items: center;
		gap: var(--studio-gap-5);
	}

	.zoom {
		display: flex;
		align-items: center;
	}

	.zoom-value {
		min-inline-size: 2.75rem;
		block-size: var(--studio-control-height-sm);
		border-radius: var(--studio-radius);
		text-align: center;
	}

	.zoom-value:hover {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}
</style>
