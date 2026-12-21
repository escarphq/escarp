<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import PanelLeftClose from '@lucide/svelte/icons/panel-left-close';
	import AssetsPanel from '../panels/assets/AssetsPanel.svelte';
	import InsertPanel from '../panels/insert/InsertPanel.svelte';
	import LayersPanel from '../panels/layers/LayersPanel.svelte';
	import {
		getStudioSession,
		PANEL_WIDTH_LIMITS,
		type LeftPanelTab
	} from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';
	import PanelTabs from '../ui/PanelTabs.svelte';
	import Splitter from '../ui/Splitter.svelte';

	const session = getStudioSession();

	const TABS: readonly { id: LeftPanelTab; label: string }[] = [
		{ id: 'layers', label: m.studio_left_tab_layers() },
		{ id: 'insert', label: m.studio_left_tab_insert() },
		{ id: 'assets', label: m.studio_left_tab_assets() }
	];
	const ID_PREFIX = 'studio-left';
</script>

<aside class="left-panel" aria-label={m.studio_left_panel_label()}>
	<header class="header">
		<PanelTabs
			label={m.studio_left_panel_label()}
			tabs={TABS}
			active={session.panels.leftTab}
			idPrefix={ID_PREFIX}
			onchange={(tab: LeftPanelTab) => (session.panels.leftTab = tab)}
		/>
		<IconButton
			icon={PanelLeftClose}
			label={m.studio_left_panel_hide()}
			size="sm"
			shortcut={session.commands.shortcut('toggle-left-panel')}
			onclick={() => (session.panels.leftOpen = false)}
		/>
	</header>
	<div
		class="body"
		role="tabpanel"
		id="{ID_PREFIX}-panel-{session.panels.leftTab}"
		aria-labelledby="{ID_PREFIX}-tab-{session.panels.leftTab}"
	>
		{#if session.panels.leftTab === 'layers'}
			<LayersPanel />
		{:else if session.panels.leftTab === 'insert'}
			<InsertPanel />
		{:else}
			<AssetsPanel />
		{/if}
	</div>
	<Splitter
		label={m.studio_left_panel_resize()}
		value={session.panels.leftWidth}
		min={PANEL_WIDTH_LIMITS.left.min}
		max={PANEL_WIDTH_LIMITS.left.max}
		edge="end"
		onchange={(width: number) => (session.panels.leftWidth = width)}
	/>
</aside>

<style>
	.left-panel {
		position: relative;
		display: grid;
		grid-template-rows: var(--studio-panel-header-height) minmax(0, 1fr);
		min-inline-size: 0;
		border-inline-end: 1px solid var(--studio-border);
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
		position: relative;
		min-block-size: 0;
		overflow: clip;
	}
</style>
