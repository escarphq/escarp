<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		describeRedactionCategory,
		REDACTION_CATEGORIES,
		type RedactionCategory
	} from './categories.ts';
	import ChoiceOption from './ChoiceOption.svelte';
	import { MAX_CASE_REFERENCE_LENGTH } from './request.ts';

	interface Props {
		category: RedactionCategory | null;
		caseReference: string;
		categoryError?: string;
		caseReferenceError?: string;
	}

	let {
		category = $bindable(),
		caseReference = $bindable(),
		categoryError,
		caseReferenceError
	}: Props = $props();

	const id = $props.id();
</script>

<fieldset aria-describedby={categoryError ? `${id}-error` : undefined}>
	<legend>{m.console_redaction_category_legend()}</legend>
	{#each REDACTION_CATEGORIES as option (option)}
		<ChoiceOption
			type="radio"
			name="{id}-category"
			checked={category === option}
			onchange={() => (category = option)}
		>
			{describeRedactionCategory(option)}
		</ChoiceOption>
	{/each}
	{#if categoryError}
		<p id="{id}-error" class="error">
			<span class="error-cue">{m.field_error_cue()}</span>
			{categoryError}
		</p>
	{/if}
</fieldset>

<div class="case">
	<TextField
		label={m.console_redaction_case()}
		hint={m.console_redaction_case_hint()}
		bind:value={caseReference}
		error={caseReferenceError}
		maxlength={MAX_CASE_REFERENCE_LENGTH}
		autocomplete="off"
		autocapitalize="none"
		spellcheck="false"
	/>
</div>

<style>
	fieldset {
		display: grid;
		gap: var(--space-1);
		min-inline-size: 0;
		margin: 0;
		padding: 0;
		border: none;
	}

	legend {
		margin-block-end: var(--space-1);
		padding: 0;
		font-weight: var(--font-weight-medium);
	}

	.case {
		max-inline-size: var(--size-header-search);
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}
</style>
