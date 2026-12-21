<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import { createListAddress, type CaseReferenceFilter } from './list-address.ts';
	import { MAX_CASE_REFERENCE_LENGTH } from './request.ts';
	import { describeCaseReferenceError } from './validation.ts';

	interface Props {
		filter: CaseReferenceFilter | null;
	}

	let { filter }: Props = $props();

	let caseReference = $derived(filter?.text ?? '');
	let typedError = $state<string>();
	let form = $state<HTMLFormElement>();

	const addressError = $derived(
		filter !== null && !filter.valid ? describeCaseReferenceError(filter.text) : undefined
	);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const wanted = caseReference.trim();
		typedError = wanted === '' ? undefined : describeCaseReferenceError(wanted);
		if (typedError) {
			await focusFirstInvalidField(form);
			return;
		}
		await goto(resolve(createListAddress(wanted === '' ? null : wanted, null)), {
			reset: false
		});
	}
</script>

<form
	method="get"
	novalidate
	bind:this={form}
	onsubmit={submit}
	aria-label={m.console_redaction_filter()}
>
	<TextField
		label={m.console_redaction_case()}
		name="case_reference"
		hint={m.console_redaction_filter_hint()}
		bind:value={caseReference}
		error={typedError ?? addressError}
		maxlength={MAX_CASE_REFERENCE_LENGTH}
		autocomplete="off"
		autocapitalize="none"
		spellcheck="false"
	/>
	<div class="actions">
		<Button type="submit">{m.console_redaction_filter_apply()}</Button>
		{#if filter !== null}
			<a href={resolve('/console/redactions')}>{m.console_redaction_filter_clear()}</a>
		{/if}
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--space-3);
		max-inline-size: var(--measure-reading);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2) var(--space-4);
	}
</style>
