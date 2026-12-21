<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import DraftList from '../drafts/DraftList.svelte';
	import OpenArticleForm from '../drafts/OpenArticleForm.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import Dialog from '../ui/Dialog.svelte';

	const session = getStudioSession();

	let dialog: HTMLDialogElement | undefined = $state();
</script>

<Dialog
	bind:element={dialog}
	title={m.studio_open_dialog_title()}
	onclose={() => (session.openArticleOpen = false)}
>
	<DraftList onopen={() => dialog?.close()} />
	<OpenArticleForm onopen={() => dialog?.close()} />
</Dialog>
