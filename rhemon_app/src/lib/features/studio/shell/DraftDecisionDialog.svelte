<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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
	const locked = $derived(pause.kind === 'elsewhere');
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
			This draft was changed in another tab or on another device. The version saved on Rhemon is
			from {formatRevisionTimestamp(pause.draft.updatedAt)}. Nothing was overwritten.
		</p>
		<ul>
			<li>
				<strong>Keep my version</strong> replaces the saved version with what you see in this tab.
			</li>
			<li>
				<strong>Use the saved version</strong> discards the changes in this tab.
			</li>
		</ul>
		<p>Download a copy first if you want to keep both.</p>
	{:else if pause.kind === 'local-copy'}
		<p>
			This browser already holds other unsaved changes of your account to the same document, for
			example from a tab where you were signed out or from another tab.
		</p>
		<ul>
			<li><strong>Keep this version</strong> replaces the older unsaved changes.</li>
			<li><strong>Open the older changes</strong> discards what you see in this tab.</li>
		</ul>
	{:else if pause.kind === 'published'}
		<p>
			This draft was published in another tab or on another device. The changes in this tab are not
			part of that revision.
		</p>
		<p>
			Save them as a new draft to continue. Check it against the published version before you
			publish it.
		</p>
	{:else if pause.kind === 'elsewhere'}
		<p>
			This draft is open in another tab. To keep both tabs from overwriting each other, only one can
			edit it.
		</p>
		{#if losesChanges}
			<p class="warning">
				The latest changes in this tab could not be handed over. Download a copy before you
				continue.
			</p>
		{/if}
	{:else}
		<p>{description.detail}</p>
		{#if sync.canBackUp}
			<p>Your changes are kept in this browser.</p>
		{/if}
	{/if}

	{#snippet actions()}
		{#if sync.unsaved}
			<ActionButton disabled={busy} onclick={download}>Download a copy</ActionButton>
		{/if}
		{#if pause.kind === 'conflict'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				Use the saved version
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.overwriteConflict())}
			>
				Keep my version
			</ActionButton>
		{:else if pause.kind === 'local-copy'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				Open the older changes
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.replaceLocalCopy())}
			>
				Keep this version
			</ActionButton>
		{:else if pause.kind === 'published' || pause.kind === 'missing'}
			<ActionButton disabled={busy} onclick={() => void decide(discardChanges)}>
				Discard my changes
			</ActionButton>
			<ActionButton
				primary
				disabled={busy}
				onclick={() => void decide(() => sync.saveAsNewDraft())}
			>
				Save as a new draft
			</ActionButton>
		{:else if pause.kind === 'elsewhere'}
			<ActionButton onclick={() => void goto(resolve('/studio'))}>Close this draft</ActionButton>
			<ActionButton primary onclick={() => session.reopen(true)}>Edit here</ActionButton>
		{:else if pause.kind === 'signed-out' || pause.kind === 'other-account'}
			<a class="sign-in" href={resolve('/login')} target="_blank">Sign in in a new tab</a>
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
