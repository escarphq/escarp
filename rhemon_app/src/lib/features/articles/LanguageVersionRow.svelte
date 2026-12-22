<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { formatLanguageName } from '#lib/features/documents/language-name.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from './address.ts';
	import type { ArticleVersion } from './api.ts';
	import { displayArticleTitle, isTitleMissing } from './title.ts';

	interface Props {
		version: ArticleVersion;
		isCurrent: boolean;
		canEdit: boolean;
		busy: boolean;
		onunlink: (version: ArticleVersion) => Promise<boolean>;
	}

	let { version, isCurrent, canEdit, busy, onunlink }: Props = $props();

	let confirming = $state(false);
	let row = $state<HTMLElement>();

	function findControl(name: 'remove' | 'confirm'): HTMLElement | undefined {
		return row?.querySelector<HTMLElement>(`[data-control="${name}"]`) ?? undefined;
	}

	async function startConfirmation(): Promise<void> {
		if (busy) return;
		confirming = true;
		await focusElement(() => findControl('confirm'));
	}

	async function cancelConfirmation(): Promise<void> {
		if (busy) return;
		confirming = false;
		await focusElement(() => findControl('remove'));
	}

	async function confirmRemoval(): Promise<void> {
		if (busy) return;
		if (await onunlink(version)) return;
		confirming = false;
		await focusElement(() => findControl('remove'));
	}

	function cancelOnEscape(event: KeyboardEvent): void {
		if (event.key !== 'Escape') return;
		event.preventDefault();
		void cancelConfirmation();
	}
</script>

<svelte:window onkeydown={confirming ? cancelOnEscape : undefined} />

<div class="row" bind:this={row}>
	<a
		class="title"
		href={resolveArticlePath(version)}
		lang={isTitleMissing(version.title) ? undefined : version.language}
		dir={isTitleMissing(version.title) ? undefined : getContentDirection(version.language)}
	>
		{displayArticleTitle(version.title)}
	</a>
	<span class="language">{formatLanguageName(version.language)}</span>
	{#if isCurrent}
		<span class="current">{m.language_versions_current()}</span>
	{:else if canEdit && !confirming}
		<Button
			variant="quiet"
			class="remove"
			data-control="remove"
			aria-label={m.language_versions_unlink_label({ article: displayArticleTitle(version.title) })}
			aria-disabled={busy ? 'true' : undefined}
			onclick={() => void startConfirmation()}
		>
			{m.language_versions_unlink()}
		</Button>
	{/if}
	{#if confirming}
		<div class="confirmation">
			<p>{m.language_versions_unlink_question()}</p>
			<div class="buttons">
				<Button
					class="danger"
					data-control="confirm"
					pending={busy}
					onclick={() => void confirmRemoval()}
				>
					{m.language_versions_unlink_confirm()}
				</Button>
				<Button
					variant="quiet"
					aria-disabled={busy ? 'true' : undefined}
					onclick={() => void cancelConfirmation()}
				>
					{m.language_versions_cancel()}
				</Button>
			</div>
		</div>
	{/if}
</div>

<style>
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0 var(--space-3);
		min-block-size: var(--size-control-sm);
		min-inline-size: 0;
	}

	.title {
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	.title:hover {
		text-decoration: underline;
	}

	.language,
	.current {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.row > :global(.remove) {
		margin-inline-start: auto;
		min-block-size: var(--size-control-sm);
		padding-inline: var(--space-2);
		margin-inline-end: calc(-1 * var(--space-2));
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-regular);
	}

	.current {
		margin-inline-start: auto;
	}

	.confirmation {
		display: flex;
		flex: 1 0 100%;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
		padding-block-start: var(--space-2);
	}

	.confirmation p {
		flex: 1 1 12rem;
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.buttons :global(.danger) {
		border-color: var(--color-danger);
		background-color: var(--color-surface);
		color: var(--color-danger);
	}

	.buttons :global(.danger:hover) {
		background-color: var(--color-surface-muted);
	}
</style>
