<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import X from '@lucide/svelte/icons/x';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';

	const session = getStudioSession();

	const GROUPS: readonly { title: string; ids: readonly string[] }[] = [
		{
			title: m.studio_shortcuts_group_tools(),
			ids: [
				'tool-select',
				'tool-hand',
				'tool-text',
				'tool-image',
				'tool-rectangle',
				'tool-ellipse',
				'tool-pen',
				'tool-pencil',
				'tool-connector'
			]
		},
		{
			title: m.studio_menu_edit(),
			ids: [
				'undo',
				'redo',
				'cut',
				'copy',
				'paste',
				'copy-style',
				'paste-style',
				'crop-image',
				'insert-citation',
				'duplicate',
				'delete',
				'select-all',
				'clear-selection',
				'nudge-left',
				'nudge-left-large'
			]
		},
		{
			title: m.studio_menu_arrange(),
			ids: [
				'layer-front',
				'layer-forward',
				'layer-backward',
				'layer-back',
				'move-layer-up',
				'move-layer-down',
				'outdent-layer',
				'indent-layer',
				'rename-layer',
				'toggle-lock',
				'connect'
			]
		},
		{
			title: m.studio_menu_view(),
			ids: [
				'zoom-in',
				'zoom-out',
				'zoom-to-fit',
				'zoom-to-selection',
				'zoom-actual-size',
				'toggle-rulers',
				'toggle-dot-grid',
				'panel-layers',
				'panel-insert',
				'panel-assets',
				'toggle-left-panel',
				'toggle-inspector',
				'toggle-panels'
			]
		}
	];

	let dialog: HTMLDialogElement | undefined = $state();

	$effect(() => {
		dialog?.showModal();
	});
</script>

<dialog
	bind:this={dialog}
	class="shortcuts"
	aria-labelledby="studio-shortcuts-title"
	onclose={() => (session.shortcutsOpen = false)}
	onclick={(event) => {
		if (event.target === dialog) dialog?.close();
	}}
>
	<header class="header">
		<h2 id="studio-shortcuts-title">{m.studio_shortcuts_title()}</h2>
		<IconButton
			icon={X}
			label={m.studio_action_close()}
			size="sm"
			onclick={() => dialog?.close()}
		/>
	</header>
	<div class="groups">
		{#each GROUPS as group (group.title)}
			<section>
				<h3>{group.title}</h3>
				<dl>
					{#each group.ids as id (id)}
						{@const command = session.commands.get(id)}
						{@const shortcut = session.commands.shortcut(id)}
						{#if command && shortcut}
							<div class="row">
								<dt>{command.label}</dt>
								<dd><kbd>{shortcut}</kbd></dd>
							</div>
						{/if}
					{/each}
					{#if group.title === m.studio_menu_view()}
						<div class="row">
							<dt>{m.studio_shortcuts_pan()}</dt>
							<dd><kbd>{m.studio_key_space()}</kbd> + {m.studio_shortcuts_drag()}</dd>
						</div>
						<div class="row">
							<dt>{m.studio_shortcuts_zoom_at_pointer()}</dt>
							<dd>
								<kbd>{session.apple ? '⌘' : m.studio_key_ctrl()}</kbd> + {m.studio_shortcuts_scroll()}
							</dd>
						</div>
					{/if}
				</dl>
			</section>
		{/each}
	</div>
</dialog>

<style>
	.shortcuts {
		inline-size: min(44rem, calc(100vw - 2rem));
		max-block-size: calc(100vh - 4rem);
		padding: 0;
		border: 0;
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		color: var(--studio-text);
		box-shadow: var(--studio-shadow-menu);
		font-size: var(--studio-font-size);
	}

	.shortcuts::backdrop {
		background-color: oklch(0% 0 0 / 0.4);
	}

	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--studio-gap-4) var(--studio-gap-4) var(--studio-gap-4) var(--studio-gap-6);
		border-block-end: 1px solid var(--studio-border);
	}

	h2 {
		font-size: var(--studio-font-size-title);
	}

	.groups {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--studio-gap-6) 2rem;
		padding: var(--studio-gap-6);
	}

	h3 {
		margin-block-end: var(--studio-gap-4);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}

	dl {
		display: grid;
		gap: var(--studio-gap-2);
	}

	.row {
		display: flex;
		justify-content: space-between;
		gap: var(--studio-gap-5);
	}

	dd {
		color: var(--studio-text-muted);
	}

	kbd {
		padding: 0 var(--studio-gap-2);
		border-radius: var(--studio-radius);
		background-color: var(--studio-raised);
		font-family: inherit;
	}
</style>
