<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PanelRightClose from '@lucide/svelte/icons/panel-right-close';
	import Inspector from '../inspector/Inspector.svelte';
	import {
		getStudioSession,
		PANEL_WIDTH_LIMITS,
		type InspectorTab
	} from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import PanelTabs from '../ui/PanelTabs.svelte';
	import Splitter from '../ui/Splitter.svelte';

	const session = getStudioSession();

	const TABS: readonly { id: InspectorTab; label: string }[] = [
		{ id: 'design', label: 'Design' },
		{ id: 'content', label: 'Content' },
		{ id: 'document', label: 'Document' }
	];
	const ID_PREFIX = 'studio-inspector';
</script>

<aside class="inspector-panel" aria-label="Inspector">
	<header class="header">
		<PanelTabs
			label="Inspector"
			tabs={TABS}
			active={session.panels.inspectorTab}
			idPrefix={ID_PREFIX}
			onchange={(tab: InspectorTab) => (session.panels.inspectorTab = tab)}
		/>
		<IconButton
			icon={PanelRightClose}
			label="Hide inspector"
			size="sm"
			shortcut={session.commands.shortcut('toggle-inspector')}
			onclick={() => (session.panels.inspectorOpen = false)}
		/>
	</header>
	<div
		class="body"
		role="tabpanel"
		id="{ID_PREFIX}-panel-{session.panels.inspectorTab}"
		aria-labelledby="{ID_PREFIX}-tab-{session.panels.inspectorTab}"
	>
		<Inspector tab={session.panels.inspectorTab} />
	</div>
	<Splitter
		label="Resize inspector"
		value={session.panels.inspectorWidth}
		min={PANEL_WIDTH_LIMITS.inspector.min}
		max={PANEL_WIDTH_LIMITS.inspector.max}
		edge="start"
		onchange={(width: number) => (session.panels.inspectorWidth = width)}
	/>
</aside>

<style>
	.inspector-panel {
		position: relative;
		display: grid;
		grid-template-rows: var(--studio-panel-header-height) minmax(0, 1fr);
		min-inline-size: 0;
		border-inline-start: 1px solid var(--studio-border);
		background-color: var(--studio-panel);
	}

	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		padding-inline: var(--studio-gap-5) var(--studio-gap-3);
		border-block-end: 1px solid var(--studio-border);
	}

	.body {
		min-block-size: 0;
		overflow-x: hidden;
		overflow-y: auto;
		scrollbar-width: thin;
	}
</style>
