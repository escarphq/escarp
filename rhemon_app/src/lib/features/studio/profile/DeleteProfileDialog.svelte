<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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
	title="Delete published page"
	locked={busy}
	onclose={() => onclose(deleted)}
>
	<p>Delete the published page of your profile permanently? No earlier version is kept.</p>
	<p>
		{#if keepsDraft}
			Your draft stays and can be published again.
		{:else}
			You have no draft, so its content is lost. Download the document from the File menu first if
			you want to keep it.
		{/if}
	</p>
	{#if problem}
		<p class="problem" role="alert">{problem}</p>
	{/if}

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>Cancel</ActionButton>
		<ActionButton primary disabled={busy} onclick={() => void deletePage()}>
			{busy ? 'Deleting…' : 'Delete page'}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	.problem {
		color: var(--studio-danger);
	}
</style>
