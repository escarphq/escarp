<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
	import { describeLanguage, listSpecificLanguages } from '../drafts/languages.ts';
	import { describeFailure } from '../drafts/messages.ts';
	import type {
		LanguageChangeOutcome,
		PublishedLanguage
	} from '../session/published-language.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import SelectField from '../ui/SelectField.svelte';

	interface Props {
		language: PublishedLanguage;
		onclose: () => void;
	}

	let { language, onclose }: Props = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let chosen = $state(untrack(() => language.current));
	let busy = $state(false);
	let outcome = $state.raw<LanguageChangeOutcome | undefined>();

	const currentName = $derived(describeLanguage(language.current));
	const chosenName = $derived(describeLanguage(chosen));
	const changes = $derived(chosen !== language.current && chosen !== UNDETERMINED_LANGUAGE);
	const options = $derived([
		...(chosen === UNDETERMINED_LANGUAGE
			? [{ value: UNDETERMINED_LANGUAGE, label: 'Choose a language' }]
			: []),
		...listSpecificLanguages(language.current)
	]);

	async function change() {
		busy = true;
		outcome = await language.change(chosen);
		busy = false;
		if (outcome.kind === 'changed') dialog?.close();
	}
</script>

<Dialog bind:element={dialog} title="Change language" locked={busy} {onclose}>
	{#if outcome?.kind === 'conflict'}
		<p class="notice" role="alert">
			The language was changed to {currentName} in the meantime. Your change was not made. Check whether
			it is still needed.
		</p>
	{:else if outcome?.kind === 'unconfirmed'}
		<p class="notice" role="alert">
			The connection was interrupted, so it is unclear whether the language was changed. Try again
			to find out. It is not changed twice.
		</p>
	{:else if outcome?.kind === 'failed'}
		<p class="notice" role="alert">
			The language was not changed. {describeFailure(outcome.failure)}
		</p>
	{/if}
	<SelectField
		label="Language of “{language.articleTitle}”"
		{options}
		value={chosen}
		disabled={busy}
		onchange={(selected: string) => (chosen = selected)}
	/>
	{#if changes}
		<p>
			<strong>From {currentName} to {chosenName}.</strong> This takes effect for everyone right away and
			applies to all revisions of the article. Your draft is not published.
		</p>
	{:else}
		<p>Choose the language the article is written in.</p>
	{/if}
	<p>
		The change and your username appear in the public language history. The language can be
		corrected later, but it cannot be set back to “Not specified”.
	</p>

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>Cancel</ActionButton>
		<ActionButton primary disabled={busy || !changes} onclick={() => void change()}>
			{busy ? 'Changing…' : changes ? `Change to ${chosenName}` : 'Change language'}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	.notice {
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
	}
</style>
