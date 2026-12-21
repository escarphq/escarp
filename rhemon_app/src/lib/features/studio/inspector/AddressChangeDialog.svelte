<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tick, type Snippet } from 'svelte';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import AddressChangeNotice from './AddressChangeNotice.svelte';
	import type { AddressChangeForm } from './address-change-form.svelte.ts';

	interface Props {
		title: string;
		form: AddressChangeForm;
		address: PublishedAddress;
		changes: boolean;
		action: string;
		fields: Snippet;
		children: Snippet;
		onclose: () => void;
	}

	let { title, form, address, changes, action, fields, children, onclose }: Props = $props();

	const formId = $props.id();

	let dialog: HTMLDialogElement | undefined = $state();

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (!changes) return;
		if (await form.submit()) return dialog?.close();
		await tick();
		dialog?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
	}
</script>

<Dialog bind:element={dialog} {title} locked={form.busy} {onclose}>
	<AddressChangeNotice {form} {address} />
	<form id={formId} onsubmit={submit}>
		{@render fields()}
	</form>
	{@render children()}

	{#snippet actions()}
		<ActionButton disabled={form.busy} onclick={() => dialog?.close()}>
			{m.studio_action_cancel()}
		</ActionButton>
		<ActionButton
			type="submit"
			form={formId}
			primary
			disabled={form.busy || !changes || form.isTaken}
		>
			{form.busy ? m.studio_address_changing() : action}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--studio-gap-5);
	}
</style>
