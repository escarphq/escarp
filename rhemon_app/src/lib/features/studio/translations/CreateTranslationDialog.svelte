<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import ChangeLanguageDialog from '../inspector/ChangeLanguageDialog.svelte';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import Dialog from '../ui/Dialog.svelte';
	import TranslationForm from './TranslationForm.svelte';

	interface Props {
		articleId: string;
	}

	let { articleId }: Props = $props();

	const session = getStudioSession();

	let dialog: HTMLDialogElement | undefined = $state();
	let settingLanguage = $state(false);

	function open(path: string) {
		dialog?.close();
		// eslint-disable-next-line svelte/no-navigation-without-resolve
		void goto(path);
	}

	function close() {
		if (!settingLanguage) session.translationOpen = false;
	}
</script>

{#if settingLanguage && session.publishedAddress}
	<ChangeLanguageDialog
		address={session.publishedAddress}
		onclose={() => (settingLanguage = false)}
	/>
{:else}
	<Dialog bind:element={dialog} title="Create translation" onclose={close}>
		<TranslationForm
			{articleId}
			hasUnsavedChanges={session.sync.unsaved}
			onopen={open}
			onsetlanguage={() => (settingLanguage = true)}
			oncancel={() => dialog?.close()}
		/>
	</Dialog>
{/if}
