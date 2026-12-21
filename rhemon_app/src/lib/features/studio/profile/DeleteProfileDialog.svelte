<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { describeFailure } from '../drafts/messages.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import type { ProfilePage } from './profile-page.svelte.ts';

	interface Props {
		page: ProfilePage;
		onclose: (deleted: boolean) => void;
	}

	let { page, onclose }: Props = $props();

	const { sync } = getStudioSession();

	let dialog: HTMLDialogElement | undefined = $state();
	let busy = $state(false);
	let deleted = false;
	let problem = $state<string | undefined>();

	const keepsDraft = $derived(sync.draft !== null || sync.unsaved);

	async function deletePage() {
		busy = true;
		const change = await page.delete();
		busy = false;
		if (!change.ok) {
			problem = describeFailure(change.failure);
			return;
		}
		deleted = true;
		dialog?.close();
	}
</script>

<Dialog
	bind:element={dialog}
	title={m.studio_profile_delete_title()}
	locked={busy}
	onclose={() => onclose(deleted)}
>
	<p>{m.studio_profile_delete_confirm()}</p>
	<p>
		{#if keepsDraft}
			{m.studio_profile_delete_keeps_draft()}
		{:else}
			{m.studio_profile_delete_no_draft()}
		{/if}
	</p>
	{#if problem}
		<p class="problem" role="alert">{problem}</p>
	{/if}

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>
			{m.studio_action_cancel()}
		</ActionButton>
		<ActionButton primary disabled={busy} onclick={() => void deletePage()}>
			{busy ? m.studio_media_deleting() : m.studio_profile_delete_action()}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	.problem {
		color: var(--studio-danger);
	}
</style>
