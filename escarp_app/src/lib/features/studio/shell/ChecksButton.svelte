<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import { revealNodes } from '../canvas/view/framing.ts';
	import ChecksPopover from '../checks/ChecksPopover.svelte';
	import {
		checkDocument,
		countDiagnostics,
		highestSeverity,
		summarizeDiagnostics,
		type Diagnostic
	} from '../checks/diagnostics.ts';
	import { NO_ISSUES_ICON, SEVERITY_ICONS } from '../checks/severity.ts';
	import { resolveElement } from '../elements/registry.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import { tooltip } from '../ui/tooltip.ts';

	const session = getStudioSession();
	const { editor } = session;

	const POPOVER_GAP = 4;
	const popoverId = $props.id();

	let trigger: HTMLButtonElement | undefined = $state();
	let anchor = $state<{ right: number; bottom: number } | undefined>();

	const diagnostics = $derived(checkDocument(editor.store.committedDocument));
	const counts = $derived(countDiagnostics(diagnostics));
	const severity = $derived(highestSeverity(counts));
	const summary = $derived(summarizeDiagnostics(counts));
	const Icon = $derived(severity ? SEVERITY_ICONS[severity] : NO_ISSUES_ICON);

	function describe(diagnostic: Diagnostic): string {
		const node =
			diagnostic.nodeId === undefined ? undefined : editor.document.nodes[diagnostic.nodeId];
		const subject = diagnostic.breakpoint ? 'Canvas' : 'Sources';
		const parts = [node ? resolveElement(node).label : subject];
		if (diagnostic.breakpoint) parts.push(BREAKPOINT_LABELS[diagnostic.breakpoint]);
		return parts.join(' · ');
	}

	function open() {
		const rect = trigger?.getBoundingClientRect();
		if (!rect) return;
		anchor = { right: innerWidth - rect.right, bottom: innerHeight - rect.top + POPOVER_GAP };
	}

	function close(returnFocus: boolean) {
		anchor = undefined;
		if (returnFocus) trigger?.focus();
	}

	async function showDiagnostic(diagnostic: Diagnostic) {
		close(false);
		const { nodeId, breakpoint } = diagnostic;
		if (breakpoint && breakpoint !== editor.breakpoint) session.setBreakpoint(breakpoint);
		if (nodeId === undefined) return;
		editor.selection.replace([nodeId]);
		await tick();
		requestAnimationFrame(() => {
			if (revealNodes(editor, [nodeId])) return;
			session.panels.leftOpen = true;
			session.panels.leftTab = 'layers';
		});
	}

	function handleWindowPointerDown(event: PointerEvent) {
		if (!anchor) return;
		const target = event.target;
		if (target instanceof Element && target.closest('[data-checks-root]')) return;
		close(false);
	}
</script>

<svelte:window onpointerdown={handleWindowPointerDown} onresize={() => close(false)} />

<button
	bind:this={trigger}
	type="button"
	class={['checks', severity ?? 'clear', { open: anchor !== undefined }]}
	aria-haspopup="dialog"
	aria-expanded={anchor !== undefined}
	aria-controls={anchor ? popoverId : undefined}
	data-checks-root
	{@attach tooltip(anchor ? undefined : 'Document checks', 'top')}
	onclick={() => (anchor ? close(false) : open())}
>
	<Icon class="studio-icon" aria-hidden="true" />
	<span>{summary}</span>
</button>

{#if anchor}
	<ChecksPopover
		id={popoverId}
		{diagnostics}
		{summary}
		right={anchor.right}
		bottom={anchor.bottom}
		{describe}
		onselect={showDiagnostic}
		onclose={close}
	/>
{/if}

<style>
	.checks {
		display: inline-flex;
		align-items: center;
		gap: var(--studio-gap-3);
		block-size: var(--studio-control-height-sm);
		padding-inline: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
		color: var(--studio-text-muted);
	}

	.checks:hover,
	.checks.open {
		background-color: var(--studio-hover);
		color: var(--studio-text);
	}

	.checks :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.clear :global(.studio-icon) {
		color: var(--studio-text-subtle);
	}

	.error :global(.studio-icon) {
		color: var(--studio-danger);
	}

	.warning :global(.studio-icon) {
		color: var(--studio-warning);
	}

	.info :global(.studio-icon) {
		color: var(--studio-info);
	}
</style>
