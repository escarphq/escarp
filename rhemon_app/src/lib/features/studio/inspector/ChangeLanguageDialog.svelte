<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
	import { hasCode } from '../drafts/failures.ts';
	import { describeLanguage, listSpecificLanguages } from '../drafts/languages.ts';
	import { describeFailure, describeLanguageChangeFailure } from '../drafts/messages.ts';
	import { findSlugProblem } from '../drafts/slug.ts';
	import { describeArticleUrl } from '../session/article-reference.ts';
	import type {
		LanguageChangeOutcome,
		PublishedLanguage
	} from '../session/published-language.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import DialogField from '../ui/DialogField.svelte';
	import SelectField from '../ui/SelectField.svelte';

	interface Props {
		language: PublishedLanguage;
		onclose: () => void;
	}

	interface TakenAddress {
		language: string;
		slug: string;
	}

	const MAX_REASON_LENGTH = 200;

	let { language, onclose }: Props = $props();

	const formId = $props.id();

	let dialog: HTMLDialogElement | undefined = $state();
	let chosen = $state(untrack(() => language.current));
	let slugInput = $state(untrack(() => language.slug));
	let reason = $state('');
	let slugError = $state<string | undefined>();
	let reasonError = $state<string | undefined>();
	let taken = $state.raw<TakenAddress | undefined>();
	let choosesAddress = $state(false);
	let busy = $state(false);
	let outcome = $state.raw<LanguageChangeOutcome | undefined>();

	const currentName = $derived(describeLanguage(language.current));
	const chosenName = $derived(describeLanguage(chosen));
	const changes = $derived(chosen !== language.current && chosen !== UNDETERMINED_LANGUAGE);
	const slug = $derived(choosesAddress ? slugInput.trim() : language.slug);
	const changesSlug = $derived(slug !== language.slug);
	const isTaken = $derived(taken?.language === chosen && taken.slug === slug);
	const options = $derived([
		...(chosen === UNDETERMINED_LANGUAGE
			? [{ value: UNDETERMINED_LANGUAGE, label: 'Choose a language' }]
			: []),
		...listSpecificLanguages(language.current)
	]);

	function findInputProblem(): boolean {
		slugError = changesSlug ? findSlugProblem(slug) : undefined;
		reasonError =
			changesSlug && reason.trim() === '' ? 'Explain why the address changes.' : undefined;
		return slugError !== undefined || reasonError !== undefined;
	}

	async function change() {
		if (busy || !changes || isTaken) return;
		if (findInputProblem()) return focusInvalidField();
		const requested = { language: chosen, slug };
		busy = true;
		outcome = await language.change({ ...requested, reason: reason.trim() });
		busy = false;
		if (outcome.kind === 'changed') return dialog?.close();
		if (outcome.kind === 'slug-taken') {
			taken = requested;
			choosesAddress = true;
		}
		if (outcome.kind === 'failed') showInputProblem(outcome.failure);
		await focusInvalidField();
	}

	async function focusInvalidField() {
		await tick();
		dialog?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
	}

	function showInputProblem(
		failure: Extract<LanguageChangeOutcome, { kind: 'failed' }>['failure']
	) {
		if (hasCode(failure, 'invalid_slug')) slugError = describeFailure(failure);
		if (hasCode(failure, 'invalid_reason')) reasonError = describeFailure(failure);
	}
</script>

<Dialog bind:element={dialog} title="Change language" locked={busy} {onclose}>
	{#if isTaken}
		<p class="notice" role="alert">
			Nothing was changed, because another article in {chosenName} already uses this address. Enter a
			different address for this article.
		</p>
	{:else if outcome?.kind === 'language-conflict'}
		<p class="notice" role="alert">
			The language was changed to {currentName} in the meantime. Your change was not made. Check whether
			it is still needed.
		</p>
	{:else if outcome?.kind === 'slug-conflict'}
		<p class="notice" role="alert">
			The address was changed to {describeArticleUrl(language.current, language.slug)} in the meantime.
			Your change was not made. Check whether it is still needed.
		</p>
	{:else if outcome?.kind === 'unconfirmed'}
		<p class="notice" role="alert">
			The connection was interrupted, so it is unclear whether the change was made. Try again to
			find out. It is not made twice.
		</p>
	{:else if outcome?.kind === 'failed'}
		<p class="notice" role="alert">
			Nothing was changed. {describeLanguageChangeFailure(outcome.failure)}
		</p>
	{/if}
	<form
		id={formId}
		onsubmit={(event) => {
			event.preventDefault();
			void change();
		}}
	>
		<SelectField
			label="Language of “{language.articleTitle}”"
			{options}
			value={chosen}
			disabled={busy}
			onchange={(selected: string) => (chosen = selected)}
		/>
		{#if choosesAddress}
			<DialogField
				label="Address"
				error={slugError ?? (isTaken ? `Already used in ${chosenName}.` : undefined)}
				disabled={busy}
				oninput={() => (slugError = undefined)}
				bind:value={slugInput}
			/>
		{/if}
		{#if changesSlug}
			<DialogField
				label="Reason for the new address"
				hint="Required. Public together with your username."
				error={reasonError}
				maxlength={MAX_REASON_LENGTH}
				disabled={busy}
				oninput={() => (reasonError = undefined)}
				bind:value={reason}
			/>
		{/if}
	</form>
	{#if changes}
		<p>
			<strong>From {currentName} to {chosenName}.</strong> This takes effect for everyone right away and
			applies to all revisions of the article. Your draft is not published.
		</p>
		{#if slug !== ''}
			<p>
				New address: <strong class="address">{describeArticleUrl(chosen, slug)}</strong>. Earlier
				addresses keep leading to the article.
			</p>
		{/if}
	{:else}
		<p>Choose the language the article is written in.</p>
	{/if}
	<p>
		The change and your username appear in the public language history. The language can be
		corrected later, but it cannot be set back to “Not specified”.
	</p>

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>Cancel</ActionButton>
		<ActionButton type="submit" form={formId} primary disabled={busy || !changes || isTaken}>
			{busy ? 'Changing…' : changes ? `Change to ${chosenName}` : 'Change language'}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--studio-gap-5);
	}

	.notice {
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
	}

	.notice,
	.address {
		overflow-wrap: anywhere;
	}
</style>
