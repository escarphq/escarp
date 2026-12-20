<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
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
	title="Change address"
	{form}
	{address}
	changes={form.changesSlug}
	action="Change address"
	{onclose}
>
	{#snippet fields()}
		<p>
			Current address:
			<strong class="address">{describeArticleUrl(address.language, address.slug)}</strong>
		</p>
		<AddressChangeFields {form} asksForReason autofocus />
	{/snippet}
	{#if form.changesSlug && form.preview !== undefined}
		<p>
			New address: <strong class="address">{form.preview}</strong>. This takes effect for everyone
			right away.
		</p>
	{/if}
	<p>
		Earlier addresses keep leading to the article. To return to one of them, enter it again. Title,
		language and content stay the same, and your draft is not published.
	</p>
</AddressChangeDialog>

<style>
	.address {
		overflow-wrap: anywhere;
	}
</style>
