<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import EllipsisVertical from '@lucide/svelte/icons/ellipsis-vertical';
	import Eye from '@lucide/svelte/icons/eye';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Redo2 from '@lucide/svelte/icons/redo-2';
	import Undo2 from '@lucide/svelte/icons/undo-2';
	import { goto } from '$app/navigation';
	import EditorHeader from '#lib/components/shell/EditorHeader.svelte';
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
	import EditorTitle from './EditorTitle.svelte';
	import FormatToolbar from './FormatToolbar.svelte';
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

{#snippet document()}
	<div class="document">
		<EditorTitle />
		<div class="actions" role="group" aria-label={m.simple_bar_document()} data-editor-bar>
			<span class="quiet">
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
			</span>
			<span
				class="publish"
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
{/snippet}

{#snippet tools()}
	<div class={['tools', { previewing: simple.previewing }]}>
		<div class="tool-row" data-editor-bar>
			{#if simple.previewing}
				<p class="preview-note">
					<strong>{m.simple_preview_label()}</strong>
					<span>{m.simple_preview_note()}</span>
				</p>
				<ReaderViewToggle bind:pressed={readerView} />
			{:else}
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
				<div class="format"><FormatToolbar bind:this={toolbar} /></div>
			{/if}
		</div>
	</div>
{/snippet}

<EditorHeader {document} {tools} />

<style>
	.document,
	.actions,
	.history,
	.with-icon {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.document {
		justify-content: space-between;
		gap: var(--space-4);
		min-block-size: calc(var(--size-control) + var(--space-2));
	}

	.actions {
		flex: none;
	}

	.quiet {
		--studio-raised: transparent;
		--studio-border-strong: transparent;
		--studio-gap-5: var(--space-3);
	}

	.publish :global([aria-disabled='true']) {
		border-color: var(--color-control-border);
		background-color: transparent;
		color: var(--color-text-muted);
		cursor: not-allowed;
	}

	.tools {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	.tools.previewing {
		background-color: var(--color-surface-muted);
	}

	.tool-row {
		--studio-control-height: var(--size-control-sm);
		--studio-icon-size: var(--size-icon);

		display: flex;
		align-items: center;
		gap: var(--space-2);
		max-inline-size: var(--width-content);
		min-block-size: 2.5rem;
		margin-inline: auto;
		padding-inline: var(--space-4);
	}

	.previewing .tool-row {
		flex-wrap: wrap;
		justify-content: space-between;
		gap: 0 var(--space-4);
	}

	.history {
		gap: var(--space-1);
		margin-inline-start: calc((var(--studio-icon-size) - var(--studio-control-height)) / 2);
	}

	.preview-note {
		display: flex;
		flex-wrap: wrap;
		gap: 0 var(--space-3);
		padding-block: var(--space-1);
		font-size: var(--font-size-sm);
	}

	.preview-note span {
		color: var(--color-text-muted);
	}

	@media (width < 48rem) {
		.document {
			flex-wrap: wrap;
			gap: 0 var(--space-2);
		}

		.document > :global(:first-child) {
			flex: 1 1 3.5rem;
		}

		.actions {
			flex: 0 1 auto;
			flex-wrap: wrap;
			gap: var(--space-1);
		}

		.quiet {
			--studio-gap-5: calc((var(--size-control) - var(--studio-icon-size)) / 2);
		}

		.publish {
			--studio-gap-5: var(--space-2);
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

	@media (width >= 48rem) {
		.tool-row {
			padding-inline: var(--space-5);
		}
	}

	@media (width >= 67rem) {
		.tool-row {
			padding-inline-start: calc(
				var(--space-5) + var(--size-margin-column) + var(--gap-margin-column)
			);
		}
	}

	@media (width < 40rem) {
		.tool-row:not(.previewing *) {
			--tool-count: 10;
			--studio-control-height: min(
				var(--size-control-sm),
				(100vw - 2 * var(--space-4)) / var(--tool-count)
			);

			gap: 0;
		}

		.history {
			gap: 0;
			margin-inline-start: 0;
		}

		.format {
			flex: 1;
		}
	}
</style>
