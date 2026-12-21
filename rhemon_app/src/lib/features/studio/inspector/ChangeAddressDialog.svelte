<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { describeArticleUrl } from '#lib/features/articles/article-reference.ts';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import AddressChangeDialog from './AddressChangeDialog.svelte';
	import AddressChangeFields from './AddressChangeFields.svelte';
	import { AddressChangeForm } from './address-change-form.svelte.ts';

	interface Props {
		address: PublishedAddress;
		onclose: () => void;
	}

	let { address, onclose }: Props = $props();

	const form = new AddressChangeForm({
		get address() {
			return address;
		},
		choosesSlug: true,
		readLanguage: () => address.language,
		send: (request) => address.changeSlug(request)
	});
</script>

<AddressChangeDialog
	title={m.studio_address_change_title()}
	{form}
	{address}
	changes={form.changesSlug}
	action={m.studio_address_change_title()}
	{onclose}
>
	{#snippet fields()}
		<p>
			{m.studio_address_current()}
			<strong class="address">{describeArticleUrl(address.language, address.slug)}</strong>
		</p>
		<AddressChangeFields {form} asksForReason autofocus />
	{/snippet}
	{#if form.changesSlug && form.preview !== undefined}
		<p>
			{m.studio_address_new()} <strong class="address">{form.preview}</strong>. {m.studio_address_new_effect()}
		</p>
	{/if}
	<p>
		{m.studio_address_earlier()}
	</p>
</AddressChangeDialog>

<style>
	.address {
		overflow-wrap: anywhere;
	}
</style>
