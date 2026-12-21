<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
			? [{ value: UNDETERMINED_LANGUAGE, label: m.studio_language_choose() }]
			: []),
		...listSpecificLanguages(address.language)
	]);
</script>

<AddressChangeDialog
	title={m.studio_language_change_title()}
	{form}
	{address}
	{changes}
	action={changes
		? m.studio_language_change_to({ language: chosenName })
		: m.studio_language_change_title()}
	{onclose}
>
	{#snippet fields()}
		<SelectField
			label={m.studio_language_field({ title: address.articleTitle })}
			{options}
			value={chosen}
			disabled={form.busy}
			onchange={(selected: string) => (chosen = selected)}
		/>
		<AddressChangeFields {form} asksForReason={form.changesSlug} />
	{/snippet}
	{#if changes}
		<p>
			<strong>{m.studio_language_from_to({ current: currentName, chosen: chosenName })}</strong>
			{m.studio_language_effect()}
		</p>
		{#if form.preview !== undefined}
			<p>
				{m.studio_address_new()} <strong class="address">{form.preview}</strong>. {m.studio_language_new_address_earlier()}
			</p>
		{/if}
	{:else}
		<p>{m.studio_language_choose_written()}</p>
	{/if}
	<p>
		{m.studio_language_public_note({ unspecified: m.studio_language_not_specified() })}
	</p>
</AddressChangeDialog>

<style>
	.address {
		overflow-wrap: anywhere;
	}
</style>
