<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { untrack } from 'svelte';
	import { hasCaptionField } from '#lib/features/documents/element-contents.ts';
	import type { Breakpoint } from '#lib/features/documents/types.ts';
	import {
		findTransferKind,
		readMediaTransfer,
		type TransferKind
	} from '../../media/media-transfer.ts';
	import { getStudioSession } from '../../session/studio-session.svelte.ts';
	import { tooltip } from '../../ui/tooltip.ts';
	import {
		BREAKPOINT_LABELS,
		describeCanvasWidthMismatch,
		findCanvasWidthMismatch
	} from '../breakpoints.ts';
	import type { Point } from '../geometry.ts';
	import EmptyChartLayer from '../../charts/EmptyChartLayer.svelte';
	import ConnectorOverlay from '../../connectors/ConnectorOverlay.svelte';
	import CropOverlay from '../../crop/CropOverlay.svelte';
	import DrawingOverlay from '../../drawing/DrawingOverlay.svelte';
	import DropHint from './DropHint.svelte';
	import { measureNodeBounds } from './framing.ts';
	import ColumnGridLayer from './ColumnGridLayer.svelte';
	import GuideLayer from './GuideLayer.svelte';
	import {
		applyGuideDraft,
		findGuideAt,
		guideAxisForRuler,
		isOverRuler,
		readGuidePosition,
		removeGuide,
		type GuideAxis,
		type GuideDraft
	} from './guides.ts';
	import Ruler from './Ruler.svelte';
	import SelectionOverlay from './SelectionOverlay.svelte';
	import Stage from './Stage.svelte';
	import UploadLayer from './UploadLayer.svelte';
	import CanvasTableEditor from '../../table/CanvasTableEditor.svelte';
	import InlineTextEditor from '../../text/InlineTextEditor.svelte';

	const session = getStudioSession();
	const { editor, interaction, drawing, crop, connecting } = session;

	const DOT_SPACING = 16;
	const MIN_DOT_SPACING = 10;
	const ARTBOARD_LABEL_OFFSET = 20;
	const RULER_AXES: readonly GuideAxis[] = ['x', 'y'];

	const descriptionId = $props.id();

	let element: HTMLDivElement | undefined = $state();
	let fittedBreakpoint: Breakpoint | undefined;
	let viewportCorner: Point | undefined;
	let transferKind = $state<TransferKind | undefined>();
	let guideDraft = $state<GuideDraft | undefined>();
	let guideCapture: { element: Element | undefined; pointerId: number } | undefined;

	const selectionBounds = $derived(measureNodeBounds(editor, editor.selectedIds));
	const rulerOrigin = $derived(editor.toScreen({ x: 0, y: 0 }));
	const rulerRanges = $derived(
		selectionBounds && {
			x: { start: selectionBounds.x, end: selectionBounds.x + selectionBounds.width },
			y: { start: selectionBounds.y, end: selectionBounds.y + selectionBounds.height }
		}
	);
	const guidesInteractive = $derived(
		!interaction.spacePressed &&
			session.tool !== 'hand' &&
			interaction.placer === undefined &&
			!drawing.active &&
			!connecting.active
	);

	const dotSpacing = $derived.by(() => {
		let spacing = DOT_SPACING * editor.viewport.zoom;
		while (spacing < MIN_DOT_SPACING) spacing *= 2;
		return spacing;
	});

	const artboardLabel = $derived({
		position: editor.viewport.toScreen({ x: 0, y: 0 }),
		name: BREAKPOINT_LABELS[editor.breakpoint],
		detail: editor.articleLayout
			? editor.articleLayoutMode === 'inherited'
				? m.studio_canvas_detail_scaled({ width: editor.stageWidth })
				: m.studio_canvas_detail_width({ width: editor.stageWidth })
			: m.studio_canvas_detail_flow({ width: editor.stageWidth })
	});

	const inlineTextEdit = $derived.by(() => {
		const request = editor.textEdit;
		const node = request && editor.document.nodes[request.id];
		return node && !hasCaptionField(node) && node.type !== 'facts' ? request : undefined;
	});

	const dropHint = $derived.by(() => {
		if (transferKind === undefined) return undefined;
		const files = transferKind === 'files';
		if (editor.editable) {
			return files ? m.studio_canvas_drop_upload_here() : m.studio_canvas_drop_insert_here();
		}
		return files ? m.studio_canvas_drop_upload_end() : m.studio_canvas_drop_insert_end();
	});

	const widthMismatch = $derived(
		editor.articleLayoutMode === 'own' && editor.articleLayout
			? findCanvasWidthMismatch(editor.breakpoint, editor.articleLayout.width)
			: undefined
	);

	$effect.pre(() => {
		void session.formulas.examine(editor.document);
		return () => session.formulas.stop();
	});

	$effect(() => {
		const breakpoint = editor.breakpoint;
		if (editor.viewport.width === 0 || breakpoint === fittedBreakpoint) return;
		fittedBreakpoint = breakpoint;
		untrack(() => editor.viewport.fitWidth(editor.stageWidth));
	});

	$effect(() => {
		void [editor.viewport.width, editor.viewport.height];
		if (element) viewportCorner = readCorner(element);
	});

	$effect(() => {
		void session.view.rulers;
		if (!element) return;
		const corner = readCorner(element);
		const previous = viewportCorner;
		viewportCorner = corner;
		if (previous) {
			untrack(() => editor.viewport.panBy(previous.x - corner.x, previous.y - corner.y));
		}
	});

	$effect(() => {
		session.canvasElement = element;
		return () => (session.canvasElement = undefined);
	});

	$effect(() => {
		const target = element;
		if (!target) return;
		const onWheel = (event: WheelEvent) => {
			if (crop.active && !event.ctrlKey && !event.metaKey) {
				event.preventDefault();
				crop.handleWheel(event, readViewportPoint(event));
				return;
			}
			interaction.wheel(event, target);
		};
		target.addEventListener('wheel', onWheel, { passive: false });
		return () => target.removeEventListener('wheel', onWheel);
	});

	$effect(() => {
		if (drawing.editId !== undefined && !drawing.editPath) untrack(() => drawing.finishEdit());
	});

	function readCorner(target: HTMLElement): Point {
		const rect = target.getBoundingClientRect();
		return { x: rect.left, y: rect.top };
	}

	function readViewportPoint(event: MouseEvent): Point {
		const corner = element ? readCorner(element) : { x: 0, y: 0 };
		return { x: event.clientX - corner.x, y: event.clientY - corner.y };
	}

	function draftGuide(event: PointerEvent, axis: GuideAxis, id: number | undefined): GuideDraft {
		const point = readViewportPoint(event);
		return {
			id,
			axis,
			position: readGuidePosition(axis, editor.toDesign(point)),
			discarding: isOverRuler(axis, point)
		};
	}

	function startGuideDrag(event: PointerEvent, axis: GuideAxis, id: number | undefined) {
		if (event.button !== 0 || editor.readerPreview || guideDraft) return;
		event.preventDefault();
		event.stopPropagation();
		const target = event.currentTarget instanceof Element ? event.currentTarget : undefined;
		target?.setPointerCapture(event.pointerId);
		guideCapture = { element: target, pointerId: event.pointerId };
		guideDraft = draftGuide(event, axis, id);
	}

	function isGuidePointer(event: PointerEvent): boolean {
		return event.pointerId === guideCapture?.pointerId;
	}

	function endGuideDrag() {
		const capture = guideCapture;
		if (capture?.element?.hasPointerCapture(capture.pointerId)) {
			capture.element.releasePointerCapture(capture.pointerId);
		}
		guideCapture = undefined;
		guideDraft = undefined;
	}

	function updateGuideDrag(event: PointerEvent) {
		if (!guideDraft || !isGuidePointer(event)) return;
		guideDraft = draftGuide(event, guideDraft.axis, guideDraft.id);
	}

	function finishGuideDrag(event: PointerEvent) {
		if (!guideDraft || !isGuidePointer(event)) return;
		const draft = draftGuide(event, guideDraft.axis, guideDraft.id);
		endGuideDrag();
		session.guides = applyGuideDraft(session.guides, draft);
	}

	function cancelGuideDrag(event: PointerEvent) {
		if (isGuidePointer(event)) endGuideDrag();
	}

	function cancelGuideDragOnEscape(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !guideDraft) return;
		event.preventDefault();
		event.stopImmediatePropagation();
		endGuideDrag();
	}

	function isWithinTextEditor(target: EventTarget | null): boolean {
		return (
			target instanceof Element &&
			target.closest('.studio-text-editor, [data-text-format-bar], [data-table-editor]') !== null
		);
	}

	function handlePointerDown(event: PointerEvent) {
		if (event.defaultPrevented) return;
		if (crop.active) crop.finish(true);
		if ((session.tableEditor || editor.textEdit) && !interaction.isPanRequest(event)) {
			if (isWithinTextEditor(event.target)) return;
			session.finishTableEdit();
		}
		const guide = findGuideAt(session.guides, event.target);
		if (guide && event.button === 0) {
			startGuideDrag(event, guide.axis, guide.id);
			return;
		}
		if (element) interaction.pointerDown(event, element);
	}

	function handleDoubleClick(event: MouseEvent) {
		if (isWithinTextEditor(event.target)) return;
		const guide = findGuideAt(session.guides, event.target);
		if (guide) {
			session.guides = removeGuide(session.guides, guide.id);
			return;
		}
		if (!element || editor.readerPreview) return;
		const rect = element.getBoundingClientRect();
		const point = { x: event.clientX - rect.left, y: event.clientY - rect.top };
		if (interaction.pressedTool) {
			drawing.doublePress(point);
			return;
		}
		const targetId = interaction.hitTest(point);
		if (targetId !== undefined && editor.document.nodes[targetId]?.type === 'group') {
			editor.enterScope(targetId);
			const innerId = interaction.hitTest(point);
			if (innerId !== undefined) editor.selection.replace([innerId]);
			return;
		}
		if (targetId !== undefined && drawing.canEdit(targetId)) {
			drawing.startEdit(targetId);
			return;
		}
		if (targetId !== undefined && crop.canStart(targetId)) {
			if (crop.hitsImage(targetId, editor.toDesign(point))) {
				session.startCrop(targetId);
				return;
			}
		}
		if (targetId !== undefined && editor.can(targetId, 'editText')) {
			session.startEditing(targetId, { x: event.clientX, y: event.clientY });
		}
	}

	function handleDragOver(event: DragEvent) {
		const kind = findTransferKind(event.dataTransfer);
		if (kind === undefined || !event.dataTransfer || editor.readerPreview) return;
		event.preventDefault();
		event.dataTransfer.dropEffect = 'copy';
		transferKind = kind;
	}

	function handleDragLeave(event: DragEvent) {
		if (!element?.contains(event.relatedTarget as Node | null)) transferKind = undefined;
	}

	function handleDrop(event: DragEvent) {
		const kind = findTransferKind(event.dataTransfer);
		transferKind = undefined;
		if (kind === undefined || !event.dataTransfer || editor.readerPreview) return;
		event.preventDefault();
		session.finishTableEdit();
		const point = readViewportPoint(event);
		if (kind === 'media') session.dropMedia(readMediaTransfer(event.dataTransfer), point);
		else session.dropFiles(event.dataTransfer.files, point);
	}

	function openContextMenu(event: MouseEvent) {
		if (!element || editor.readerPreview || isWithinTextEditor(event.target)) return;
		event.preventDefault();
		const rect = element.getBoundingClientRect();
		const targetId = interaction.hitTest({
			x: event.clientX - rect.left,
			y: event.clientY - rect.top
		});
		if (targetId !== undefined && !editor.selection.has(targetId)) {
			editor.selection.replace([targetId]);
		}
		session.openContextMenu({ x: event.clientX, y: event.clientY, targetId });
	}
</script>

<svelte:window
	onkeydowncapture={cancelGuideDragOnEscape}
	onpointermove={updateGuideDrag}
	onpointerup={finishGuideDrag}
	onpointercancel={cancelGuideDrag}
/>

<div class={['canvas-area', { 'with-rulers': session.view.rulers }]}>
	{#if session.view.rulers}
		<div class="corner" aria-hidden="true"></div>
		{#each RULER_AXES as axis (axis)}
			<Ruler
				{axis}
				projection={{ origin: rulerOrigin[axis], scale: editor.screenScale }}
				range={rulerRanges?.[axis]}
				theme={session.theme}
				onguidestart={(event: PointerEvent) =>
					startGuideDrag(event, guideAxisForRuler(axis), undefined)}
			/>
		{/each}
	{/if}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div
		bind:this={element}
		bind:clientWidth={editor.viewport.width}
		bind:clientHeight={editor.viewport.height}
		class={[
			'viewport',
			{
				dots: session.view.dotGrid,
				grab: interaction.spacePressed || session.tool === 'hand',
				panning: interaction.panning,
				placing: interaction.placer !== undefined || drawing.tool !== undefined || connecting.active
			}
		]}
		style:background-position="{editor.viewport.x}px {editor.viewport.y}px"
		style:background-size="{dotSpacing}px {dotSpacing}px"
		role="application"
		tabindex="0"
		aria-label={m.studio_canvas_label()}
		aria-describedby={descriptionId}
		onpointerdown={handlePointerDown}
		ondblclick={handleDoubleClick}
		onpointermove={(event) => element && interaction.pointerMove(event, element)}
		onpointerup={(event) => element && interaction.pointerUp(event, element)}
		onpointercancel={(event) => interaction.pointerCancel(event)}
		onpointerleave={() => interaction.pointerLeave()}
		oncontextmenu={openContextMenu}
		ondragover={handleDragOver}
		ondragleave={handleDragLeave}
		ondrop={handleDrop}
	>
		<p id={descriptionId} class="visually-hidden">
			{m.studio_canvas_description()}
		</p>
		<span
			class="artboard-label"
			style:left="{Math.round(artboardLabel.position.x)}px"
			style:top="{Math.round(artboardLabel.position.y - ARTBOARD_LABEL_OFFSET)}px"
		>
			<strong>{artboardLabel.name}</strong>
			{artboardLabel.detail}
			{#if widthMismatch}
				<span
					class="width-warning"
					role="presentation"
					onpointerdown={(event) => event.stopPropagation()}
					{@attach tooltip(
						{
							label: m.studio_canvas_width_warning(),
							detail: describeCanvasWidthMismatch(widthMismatch)
						},
						'top'
					)}
				>
					<TriangleAlert class="studio-icon" aria-hidden="true" />
					{m.studio_canvas_renders_as({ label: BREAKPOINT_LABELS[widthMismatch.renderedAs] })}
				</span>
			{/if}
		</span>
		<Stage
			{editor}
			resolveMedia={session.media.store.resolve}
			describeMediaProblem={session.media.store.describeProblem}
			formulas={session.formulas}
			theme={session.view.artboardTheme}
			language={session.language}
			profile={session.profile?.header}
		/>
		{#if !editor.readerPreview}
			<ColumnGridLayer {editor} />
			<GuideLayer
				{editor}
				guides={session.guides}
				draft={guideDraft}
				interactive={guidesInteractive}
			/>
			<SelectionOverlay
				{editor}
				{interaction}
				editingId={session.tableEditor?.id ??
					editor.textEdit?.id ??
					drawing.editPath?.id ??
					crop.id}
				quiet={session.tableEditor !== undefined}
			/>
			<ConnectorOverlay {editor} {connecting} />
			<DrawingOverlay {editor} {drawing} />
			<UploadLayer />
			<EmptyChartLayer />
			{#if crop.active && element}
				<CropOverlay {crop} host={element} />
			{/if}
			{#if inlineTextEdit && element}
				{#key inlineTextEdit.id}
					<InlineTextEditor request={inlineTextEdit} host={element} />
				{/key}
			{/if}
			{#if session.tableEditor && element}
				{#key session.tableEditor}
					<CanvasTableEditor table={session.tableEditor} container={element} />
				{/key}
			{/if}
			{#if dropHint}
				<DropHint text={dropHint} />
			{/if}
		{/if}
	</div>
</div>

<style>
	.canvas-area {
		display: grid;
		grid-template: 'viewport' minmax(0, 1fr) / minmax(0, 1fr);
		inline-size: 100%;
		block-size: 100%;
	}

	.with-rulers {
		grid-template:
			'corner top' var(--studio-ruler-size)
			'left viewport' minmax(0, 1fr)
			/ var(--studio-ruler-size) minmax(0, 1fr);
	}

	.corner {
		grid-area: corner;
		z-index: var(--studio-layer-rulers);
		border-block-end: 1px solid var(--studio-border);
		border-inline-end: 1px solid var(--studio-border);
		background-color: var(--studio-chrome);
	}

	.viewport {
		position: relative;
		grid-area: viewport;
		overflow: hidden;
		background-color: var(--studio-workspace);
		touch-action: none;
		cursor: default;
	}

	.dots {
		background-image: radial-gradient(
			circle at 1px 1px,
			var(--studio-workspace-dot) 1px,
			transparent 1.25px
		);
	}

	.grab {
		cursor: grab;
	}

	.panning {
		cursor: grabbing;
	}

	.placing {
		cursor: crosshair;
	}

	.artboard-label {
		position: absolute;
		display: flex;
		gap: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		white-space: nowrap;
		pointer-events: none;
	}

	.artboard-label strong {
		color: var(--studio-text-muted);
		font-weight: var(--font-weight-semibold);
	}

	.width-warning {
		display: inline-flex;
		align-items: center;
		gap: var(--studio-gap-2);
		color: var(--studio-warning);
		pointer-events: auto;
	}

	.width-warning :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}
</style>
