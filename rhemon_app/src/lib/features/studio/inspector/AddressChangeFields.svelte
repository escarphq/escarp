<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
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
		label={m.studio_publish_field_address()}
		hint={m.studio_address_hint_slug()}
		{autofocus}
		error={form.slugError ??
			(form.isTaken
				? m.studio_address_taken({ language: describeLanguage(form.language) })
				: undefined)}
		disabled={form.busy}
		oninput={() => (form.slugError = undefined)}
		bind:value={form.slugInput}
	/>
{/if}
{#if asksForReason}
	<DialogField
		label={m.studio_address_reason_label()}
		hint={m.studio_address_reason_hint()}
		error={form.reasonError}
		maxlength={MAX_REASON_LENGTH}
		disabled={form.busy}
		oninput={() => (form.reasonError = undefined)}
		bind:value={form.reason}
	/>
{/if}
