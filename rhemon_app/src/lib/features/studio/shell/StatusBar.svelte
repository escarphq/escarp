<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { toInlineLabel } from '../inline-label.ts';
	import Minus from '@lucide/svelte/icons/minus';
	import Plus from '@lucide/svelte/icons/plus';
	import { describeHeightProblem } from '../canvas/breakpoints.ts';
	import { describeDocumentLimitProblem } from '../core/document-limits.ts';
	import type { DrawingToolId } from '../drawing/drawing.svelte.ts';
	import { isConnector } from '../connectors/connections.ts';
	import { describeNode, resolveElement } from '../elements/registry.ts';
	import { getLayerTreeState } from '../panels/layers/layer-tree-state.svelte.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import { findTool } from '../session/tools.ts';
	import type { TableEditor } from '../table/table-editor.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import MenuList from '../ui/MenuList.svelte';
	import { commandEntry } from './menus.ts';
	import { separator } from '../ui/menu.ts';
	import ChecksButton from './ChecksButton.svelte';

	const session = getStudioSession();
	const { editor, drawing } = session;
	const layerTree = getLayerTreeState(session);

	const PERCENT = 100;
	const DRAWING_HINTS: Readonly<Record<DrawingToolId, () => string>> = {
		pencil: m.studio_status_hint_pencil,
		pen: m.studio_status_hint_pen
	};

	const selectionText = $derived.by(() => {
		const ids = editor.selectedIds;
		if (ids.length === 0) return m.studio_status_no_selection();
		if (ids.length > 1) return m.studio_status_elements_selected({ count: ids.length });
		const node = editor.document.nodes[ids[0]];
		const box = editor.boxes.get(ids[0]);
		const label = node ? resolveElement(node).label : m.studio_status_element();
		if (isConnector(node)) return `${label} · ${describeNode(node, editor.document)}`;
		if (!box) return label;
		return m.studio_status_selection_box({
			label,
			width: Math.round(box.width),
			height: Math.round(box.height),
			x: Math.round(box.x),
			y: Math.round(box.y)
		});
	});

	function describeTableHint(table: TableEditor): string {
		const { limitProblem } = editor.store;
		return (
			table.notice ??
			session.textNotice ??
			(limitProblem && describeDocumentLimitProblem(limitProblem)) ??
			(editor.textEdit ? m.studio_status_hint_table_text() : m.studio_status_hint_table_cells())
		);
	}

	const hint = $derived.by(() => {
		const { notice } = session.clipboard;
		if (editor.readerPreview) {
			return { text: notice ?? m.studio_status_hint_reader_preview(), informative: true };
		}
		if (session.crop.active) {
			return { text: m.studio_status_hint_cropping(), informative: true };
		}
		if (session.tableEditor)
			return { text: describeTableHint(session.tableEditor), informative: true };
		if (editor.textEdit) {
			return {
				text: session.textNotice ?? m.studio_status_hint_editing_text(),
				informative: true
			};
		}
		if (notice) return { text: notice, informative: true };
		if (layerTree.notice) return { text: layerTree.notice, informative: true };
		if (session.textNotice) return { text: session.textNotice, informative: true };
		if (session.uploadNotice) return { text: session.uploadNotice, informative: true };
		const { heightProblem, limitProblem } = editor.store;
		if (limitProblem) {
			return { text: describeDocumentLimitProblem(limitProblem), informative: true };
		}
		if (heightProblem) return { text: describeHeightProblem(heightProblem), informative: true };
		if (drawing.notice) return { text: drawing.notice, informative: true };
		if (drawing.editPath) return { text: m.studio_status_hint_edit_path(), informative: true };
		const tool = findTool(session.tool);
		if (tool.drawing) return { text: DRAWING_HINTS[tool.drawing](), informative: true };
		if (tool.shape) {
			return {
				text: m.studio_status_hint_place_shape({ shape: toInlineLabel(tool.label) }),
				informative: true
			};
		}
		if (session.tool === 'connector') {
			return { text: m.studio_status_hint_connector(), informative: true };
		}
		if (session.tool === 'hand') return { text: m.studio_status_hint_hand(), informative: true };
		if (!editor.editable) return { text: session.freeLayoutReason(), informative: true };
		if (editor.scoped) {
			return { text: m.studio_status_hint_in_group(), informative: true };
		}
		return {
			text: m.studio_status_hint_default(),
			informative: false
		};
	});

	const dimensions = $derived.by(() => {
		const label = BREAKPOINT_LABELS[editor.breakpoint];
		const layout = editor.articleLayout;
		if (layout) return `${label} · ${layout.width} × ${editor.articleHeight ?? layout.height}`;
		return m.studio_status_dimensions_flow({ label, width: editor.stageWidth });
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
				label={m.studio_command_zoom_out()}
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
				aria-label={m.studio_status_zoom_options()}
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
				label={m.studio_command_zoom_in()}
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
		label={m.studio_status_zoom()}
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
