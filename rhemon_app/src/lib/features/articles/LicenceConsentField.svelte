<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import {
		describeLicenceTerms,
		type LicenceConsentState,
		type LicenceConsentVariant
	} from './licence.ts';

	interface Props {
		state: LicenceConsentState;
		variant: LicenceConsentVariant;
		checked: boolean;
		error?: string;
		input?: HTMLInputElement;
	}

	let {
		state: consent,
		variant,
		checked = $bindable(),
		error,
		input = $bindable()
	}: Props = $props();

	const id = $props.id();
	const hintId = `${id}-hint`;
	const errorId = `${id}-error`;

	const terms = $derived(describeLicenceTerms(consent.licence));
	const label = $derived(describeLabel(variant, terms.name, terms.shortName));
	const hint = $derived(
		variant === 'profile' ? m.licence_consent_hint_profile() : m.licence_consent_hint_article()
	);

	function describeLabel(current: LicenceConsentVariant, name: string, shortName: string): string {
		switch (current) {
			case 'article':
				return m.licence_consent_label_article({ name, shortName });
			case 'translation':
				return m.licence_consent_label_translation({ name, shortName });
			case 'profile':
				return m.licence_consent_label_profile({ name, shortName });
		}
	}
</script>

<div class="consent" class:invalid={error}>
	{#if consent.reason === 'terms_changed'}
		<p class="changed">{m.licence_consent_terms_changed()}</p>
	{/if}
	<label>
		<input
			bind:this={input}
			bind:checked
			type="checkbox"
			name="licence-consent"
			aria-describedby={error ? `${errorId} ${hintId}` : hintId}
			aria-invalid={error ? 'true' : undefined}
		/>
		<span>{label}</span>
	</label>
	<p id={hintId} class="hint">
		{hint}
		{#if terms.url}
			<a href={terms.url} rel="external license noopener noreferrer" target="_blank">
				{m.licence_consent_read({ shortName: terms.shortName })}
				<span class="visually-hidden">{m.licence_consent_new_tab()}</span>
			</a>
		{/if}
	</p>
	{#if error}
		<p id={errorId} class="error"><span class="error-cue">{m.field_error_cue()}</span> {error}</p>
	{/if}
</div>

<style>
	.consent {
		display: grid;
		gap: var(--space-2);
		padding: var(--consent-padding, var(--space-3) var(--space-4));
		border: solid var(--color-border);
		border-width: var(--consent-border-width, var(--border-width-thin));
		border-radius: var(--radius-md);
		background-color: var(--consent-background, var(--color-surface-muted));
	}

	.consent.invalid {
		border-color: var(--color-danger);
	}

	label {
		display: grid;
		grid-template-columns: auto 1fr;
		align-items: start;
		gap: var(--space-2);
		font-weight: var(--font-weight-medium);
		line-height: var(--line-height-normal);
		cursor: pointer;
	}

	input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}

	p {
		margin: 0;
		line-height: var(--line-height-normal);
		overflow-wrap: anywhere;
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.changed {
		font-weight: var(--font-weight-medium);
	}

	.error-cue {
		font-weight: var(--font-weight-semibold);
	}

	.error {
		color: var(--color-danger);
		font-size: var(--font-size-sm);
	}
</style>
