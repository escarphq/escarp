<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
	import Eye from '@lucide/svelte/icons/eye';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Redo2 from '@lucide/svelte/icons/redo-2';
	import Undo2 from '@lucide/svelte/icons/undo-2';
	import { goto } from '$app/navigation';
	import { resolveArticlePath, resolveTranslationPath } from '#lib/features/articles/address.ts';
	import ReaderViewToggle from '#lib/features/reader/ReaderViewToggle.svelte';
	import { EDIT_ROUTES, STUDIO_ROUTES } from '#lib/features/studio/editor-routes.ts';
	import { switchEditor } from '#lib/features/studio/shell/switch-editor.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import IconButton from '#lib/features/studio/ui/IconButton.svelte';
	import { tooltip } from '#lib/features/studio/ui/tooltip.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { ActionMenuEntry } from './action-menu.ts';
	import ActionMenu from './ActionMenu.svelte';
	import FormatToolbar from './FormatToolbar.svelte';
	import SaveStatus from './SaveStatus.svelte';
	import { getSimpleEditor } from './simple-editor.svelte.ts';
	import { describeShortcut } from './toolbar.ts';

	interface Props {
		readerView: boolean;
	}

	let { readerView = $bindable() }: Props = $props();

	const simple = getSimpleEditor();
	const { session } = simple;
	const { commands, apple } = session;

	let toolbar: { focus: () => void } | undefined = $state();

	const publishable = $derived(commands.get('publish')?.isAvailable() ?? false);
	const publishReason = $derived(
		publishable ? undefined : commands.get('publish')?.unavailableReason?.()
	);

	export function focusToolbar() {
		toolbar?.focus();
	}

	function open(path: string) {
		// eslint-disable-next-line svelte/no-navigation-without-resolve
		void goto(path);
	}

	function listDocumentActions(): ActionMenuEntry[] {
		const { articleId } = session;
		const articleActions =
			articleId === undefined
				? []
				: [
						{
							id: 'view-article',
							label: m.studio_menu_view_published_article(),
							run: () => open(resolveArticlePath({ slug: articleId }))
						},
						{
							id: 'translate',
							label: m.studio_command_create_translation(),
							run: () => open(resolveTranslationPath(articleId))
						}
					];
		return [
			{
				id: 'studio',
				label: m.simple_open_in_studio(),
				run: () => void switchEditor(session, STUDIO_ROUTES)
			},
			...articleActions,
			{
				id: 'download',
				label: m.studio_command_download_document(),
				run: () => commands.run('download-document')
			},
			{ id: 'drafts', label: m.simple_all_drafts(), run: () => open(EDIT_ROUTES.home()) }
		];
	}
</script>

<div class="bar" data-editor-bar>
	{#if simple.previewing}
		<div class="reader-view"><ReaderViewToggle bind:pressed={readerView} /></div>
	{:else}
		<div class="format"><FormatToolbar bind:this={toolbar} /></div>
		<div class="history">
			<IconButton
				icon={Undo2}
				label={m.studio_menu_undo()}
				shortcut={describeShortcut(apple, 'Z')}
				disabled={!simple.undoable}
				reason={m.studio_menubar_nothing_to_undo()}
				onmousedown={(event: MouseEvent) => event.preventDefault()}
				onclick={() => simple.undo()}
			/>
			<IconButton
				icon={Redo2}
				label={m.studio_menu_redo()}
				shortcut={describeShortcut(apple, 'Z', true)}
				disabled={!simple.redoable}
				reason={m.studio_menubar_nothing_to_redo()}
				onmousedown={(event: MouseEvent) => event.preventDefault()}
				onclick={() => simple.redo()}
			/>
		</div>
	{/if}
	<div class="document" role="group" aria-label={m.simple_bar_document()}>
		<SaveStatus />
		<ActionButton onclick={() => simple.togglePreview()}>
			<span class="with-icon">
				{#if simple.previewing}
					<Pencil class="studio-icon" aria-hidden="true" />
					<span class="caption">{m.simple_bar_edit()}</span>
				{:else}
					<Eye class="studio-icon" aria-hidden="true" />
					<span class="caption">{m.studio_menubar_preview()}</span>
				{/if}
			</span>
		</ActionButton>
		<span
			{@attach tooltip(
				publishReason ? { label: m.studio_command_publish(), detail: publishReason } : undefined
			)}
		>
			<ActionButton
				primary
				aria-disabled={!publishable || undefined}
				aria-haspopup="dialog"
				title={publishReason}
				onclick={() => {
					if (publishable) commands.run('publish');
				}}
			>
				{m.studio_command_publish()}
			</ActionButton>
		</span>
		<ActionMenu
			icon={EllipsisVertical}
			label={m.simple_bar_more()}
			align="end"
			entries={listDocumentActions}
		/>
	</div>
</div>

<style>
	.bar {
		position: sticky;
		inset-block-start: 0;
		z-index: var(--studio-layer-chrome);
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-1) var(--space-2);
		padding-block: var(--space-2);
		border-block-end: var(--border-width-thin) solid var(--color-border);
		background-color: var(--color-background);
	}

	.history,
	.document {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.history {
		gap: var(--space-1);
		margin-inline-start: auto;
	}

	.document :global([aria-disabled='true']) {
		opacity: 0.55;
		cursor: not-allowed;
	}

	.with-icon {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	@media (width < 40rem) {
		.bar {
			--studio-control-height: var(--size-control-sm);
			--studio-gap-5: var(--space-2);

			column-gap: 0;
			padding-block: var(--space-1);
		}

		.document {
			order: -1;
			flex: 1 1 100%;
			gap: var(--space-1);
			min-inline-size: 0;
		}

		.document :global(.save-status) {
			flex: 1;
			padding-inline: 0;
			font-size: var(--font-size-xs);
		}

		.format,
		.history {
			--tool-count: 10;
			--studio-control-height: min(
				var(--size-control-sm),
				(100vw - 2 * var(--space-4)) / var(--tool-count)
			);

			display: flex;
			gap: 0;
		}

		.format {
			flex: 1;
		}

		.with-icon .caption {
			position: absolute;
			inline-size: 1px;
			block-size: 1px;
			overflow: hidden;
			clip-path: inset(50%);
			white-space: nowrap;
		}
	}
</style>
