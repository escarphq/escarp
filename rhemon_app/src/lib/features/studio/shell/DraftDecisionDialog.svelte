<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import type { SyncPause } from '../drafts/draft-sync.svelte.ts';
	import { describePause } from '../drafts/messages.ts';
	import { downloadDocument } from '../session/download.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';

	interface Props {
		pause: SyncPause;
	}

	let { pause }: Props = $props();

	const session = getStudioSession();
	const { sync } = session;

	let busy = $state(false);

	const description = $derived(describePause(pause));
	const locked = $derived(
		pause.kind === 'elsewhere' || (pause.kind === 'redacted' && !pause.final)
	);
	const losesChanges = $derived(locked && sync.unsaved && !sync.storedLocally);

	async function decide(action: () => Promise<unknown>) {
		busy = true;
		try {
			await action();
		} finally {
			busy = false;
		}
	}

	async function discardChanges() {
		session.finished = true;
		await sync.discard();
		session.reopen();
	}

	function download() {
		downloadDocument(session.readCurrentDocument(), session.fileName);
	}
</script>

<Dialog title={description.label} {locked} onclose={() => (session.draftDecisionOpen = false)}>
	{#if pause.kind === 'conflict'}
		<p>
			{m.studio_decision_conflict({ date: formatRevisionTimestamp(pause.draft.updatedAt) })}
		</p>
		<ul>
			<li>
				<strong>{m.studio_decision_keep_mine()}</strong>
				{m.studio_decision_keep_mine_effect()}
			</li>
			<li>
				<strong>{m.studio_decision_use_saved()}</strong>
				{m.studio_decision_use_saved_effect()}
			</li>
		</ul>
		<p>{m.studio_decision_download_first()}</p>
	{:else if pause.kind === 'local-copy'}
		<p>
			{m.studio_decision_local_copy()}
		</p>
		<ul>
			<li>
				<strong>{m.studio_decision_keep_this()}</strong>
				{m.studio_decision_keep_this_effect()}
			</li>
			<li>
				<strong>{m.studio_decision_open_older()}</strong>
				{m.studio_decision_open_older_effect()}
			</li>
		</ul>
	{:else if pause.kind === 'published'}
		<p>
			{m.studio_decision_published_changes()}
		</p>
		<p>
			{m.studio_decision_published_continue()}
		</p>
	{:else if pause.kind === 'redacted'}
		<p>{description.detail}</p>
	{:else if pause.kind === 'elsewhere'}
		<p>
			{m.studio_decision_elsewhere()}
		</p>
		{#if losesChanges}
			<p class="warning">
				{m.studio_decision_elsewhere_lost()}
			</p>
		{/if}
	{:else}
		<p>{description.detail}</p>
		{#if sync.canBackUp}
			<p>{m.studio_status_backed_up()}</p>
		{/if}
	{/if}

	{#snippet actions()}
		{#if sync.unsaved}
			<ActionButton disabled={busy} onclick={download}>
				{m.studio_decision_download_copy()}
			</ActionButton>
		{/if}
		{#if pause.kind === 'conflict'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				{m.studio_decision_use_saved()}
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.overwriteConflict())}
			>
				{m.studio_decision_keep_mine()}
			</ActionButton>
		{:else if pause.kind === 'local-copy'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				{m.studio_decision_open_older()}
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.replaceLocalCopy())}
			>
				{m.studio_decision_keep_this()}
			</ActionButton>
		{:else if pause.kind === 'published' || pause.kind === 'missing'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				{m.studio_decision_discard()}
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.saveAsNewDraft())}
			>
				{m.studio_decision_save_as_new()}
			</ActionButton>
		{:else if pause.kind === 'elsewhere'}
			<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
			<ActionButton onclick={() => void goto(session.routes.home())}>
				{m.studio_decision_close_draft()}
			</ActionButton>
			<ActionButton primary onclick={() => session.reopen(true)}>
				{m.studio_decision_edit_here()}
			</ActionButton>
		{:else if pause.kind === 'signed-out' || pause.kind === 'other-account'}
			<a class="sign-in" href={resolve('/login')} target="_blank">
				{m.studio_action_sign_in_new_tab()}
			</a>
		{/if}
	{/snippet}
</Dialog>

<style>
	ul {
		display: grid;
		gap: var(--studio-gap-3);
		margin: 0;
		padding-inline-start: var(--studio-gap-6);
	}

	.warning {
		color: var(--studio-warning);
	}

	.sign-in {
		align-self: center;
		color: var(--studio-accent-text);
		font-weight: var(--font-weight-semibold);
	}
</style>
