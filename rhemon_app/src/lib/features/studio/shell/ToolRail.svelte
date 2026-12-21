<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import Keyboard from '@lucide/svelte/icons/keyboard';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { TOOLS } from '../session/tools.ts';
	import IconButton from '../ui/IconButton.svelte';
	import MenuList from '../ui/MenuList.svelte';
	import { listMoreTools } from './more-tools.ts';

	const session = getStudioSession();

	const GROUPS = [
		TOOLS.filter((tool) => tool.id === 'select' || tool.id === 'hand'),
		TOOLS.filter((tool) => tool.id === 'text' || tool.id === 'image'),
		TOOLS.filter((tool) => tool.shape !== undefined),
		TOOLS.filter((tool) => tool.drawing !== undefined || tool.id === 'connector')
	];

	let moreAnchor = $state<{ x: number; y: number } | undefined>();
</script>

<div
	class="tool-rail"
	role="toolbar"
	aria-label={m.studio_toolrail_label()}
	aria-orientation="vertical"
>
	{#each GROUPS as group, index (index)}
		{#if index > 0}
			<span class="separator" aria-hidden="true"></span>
		{/if}
		{#each group as tool (tool.id)}
			{@const reason = session.toolUnavailableReason(tool.id)}
			<IconButton
				icon={tool.icon}
				label={tool.label}
				shortcut={session.commands.shortcut(`tool-${tool.id}`)}
				active={session.tool === tool.id}
				disabled={reason !== undefined}
				{reason}
				placement="right"
				onclick={() => session.setTool(tool.id)}
			/>
		{/each}
	{/each}
	<span class="separator" aria-hidden="true"></span>
	<IconButton
		icon={Ellipsis}
		label={m.studio_toolrail_more_tools()}
		placement="right"
		aria-haspopup="menu"
		aria-expanded={moreAnchor !== undefined}
		onclick={(event: MouseEvent & { currentTarget: HTMLButtonElement }) => {
			const rect = event.currentTarget.getBoundingClientRect();
			moreAnchor = moreAnchor ? undefined : { x: rect.right + 4, y: rect.top };
		}}
	/>
	<div class="spacer"></div>
	<IconButton
		icon={Keyboard}
		label={m.studio_command_keyboard_shortcuts()}
		shortcut={session.commands.shortcut('show-shortcuts')}
		placement="right"
		onclick={() => session.commands.run('show-shortcuts')}
	/>
</div>

{#if moreAnchor}
	<MenuList
		entries={listMoreTools(session)}
		label={m.studio_toolrail_more_tools()}
		x={moreAnchor.x}
		y={moreAnchor.y}
		focusFirst
		onclose={() => (moreAnchor = undefined)}
	/>
	<button
		type="button"
		class="dismiss"
		aria-label={m.studio_toolrail_close_menu()}
		tabindex="-1"
		onclick={() => (moreAnchor = undefined)}
	></button>
{/if}

<style>
	.tool-rail {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--studio-gap-1);
		padding-block: var(--studio-gap-4);
		border-inline-end: 1px solid var(--studio-border);
		background-color: var(--studio-chrome);
	}

	.tool-rail :global(.icon-button) {
		inline-size: 2rem;
		block-size: 2rem;
	}

	.separator {
		inline-size: 1.25rem;
		block-size: 1px;
		margin-block: var(--studio-gap-3);
		background-color: var(--studio-border-strong);
	}

	.spacer {
		flex: 1;
	}

	.dismiss {
		position: fixed;
		inset: 0;
		z-index: calc(var(--studio-layer-menu) - 1);
	}
</style>
