<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { UNDETERMINED_LANGUAGE } from '#lib/features/documents/content-languages.ts';
	import { describeLanguage, listSpecificLanguages } from '../drafts/languages.ts';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import SelectField from '../ui/SelectField.svelte';
	import AddressChangeDialog from './AddressChangeDialog.svelte';
	import AddressChangeFields from './AddressChangeFields.svelte';
	import { AddressChangeForm } from './address-change-form.svelte.ts';

	interface Props {
		address: PublishedAddress;
		onclose: () => void;
	}

	let { address, onclose }: Props = $props();

	let chosen = $state(untrack(() => address.language));

	const form = new AddressChangeForm({
		get address() {
			return address;
		},
		choosesSlug: false,
		readLanguage: () => chosen,
		send: (request) => address.changeLanguage(request)
	});

	const currentName = $derived(describeLanguage(address.language));
	const chosenName = $derived(describeLanguage(chosen));
	const changes = $derived(chosen !== address.language && chosen !== UNDETERMINED_LANGUAGE);
	const options = $derived([
		...(chosen === UNDETERMINED_LANGUAGE
			? [{ value: UNDETERMINED_LANGUAGE, label: 'Choose a language' }]
			: []),
		...listSpecificLanguages(address.language)
	]);
</script>

<AddressChangeDialog
	title="Change language"
	{form}
	{address}
	{changes}
	action={changes ? `Change to ${chosenName}` : 'Change language'}
	{onclose}
>
	{#snippet fields()}
		<SelectField
			label="Language of “{address.articleTitle}”"
			{options}
			value={chosen}
			disabled={form.busy}
			onchange={(selected: string) => (chosen = selected)}
		/>
		<AddressChangeFields {form} asksForReason={form.changesSlug} />
	{/snippet}
	{#if changes}
		<p>
			<strong>From {currentName} to {chosenName}.</strong> This takes effect for everyone right away and
			applies to all revisions of the article. Your draft is not published.
		</p>
		{#if form.preview !== undefined}
			<p>
				New address: <strong class="address">{form.preview}</strong>. Earlier addresses keep leading
				to the article.
			</p>
		{/if}
	{:else}
		<p>Choose the language the article is written in.</p>
	{/if}
	<p>
		The change and your username are public. The language can be corrected later, but it cannot be
		set back to “Not specified”.
	</p>
</AddressChangeDialog>

<style>
	.address {
		overflow-wrap: anywhere;
	}
</style>
