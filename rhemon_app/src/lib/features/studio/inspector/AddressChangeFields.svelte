<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeLanguage } from '../drafts/languages.ts';
	import DialogField from '../ui/DialogField.svelte';
	import type { AddressChangeForm } from './address-change-form.svelte.ts';

	interface Props {
		form: AddressChangeForm;
		asksForReason: boolean;
		autofocus?: boolean;
	}

	const MAX_REASON_LENGTH = 200;

	let { form, asksForReason, autofocus = false }: Props = $props();
</script>

{#if form.choosesSlug}
	<DialogField
		label="Address"
		hint="Lowercase letters, digits and single hyphens."
		{autofocus}
		error={form.slugError ??
			(form.isTaken ? `Already taken in ${describeLanguage(form.language)}.` : undefined)}
		disabled={form.busy}
		oninput={() => (form.slugError = undefined)}
		bind:value={form.slugInput}
	/>
{/if}
{#if asksForReason}
	<DialogField
		label="Reason for the new address"
		hint="Required. Public together with your username."
		error={form.reasonError}
		maxlength={MAX_REASON_LENGTH}
		disabled={form.busy}
		oninput={() => (form.reasonError = undefined)}
		bind:value={form.reason}
	/>
{/if}
