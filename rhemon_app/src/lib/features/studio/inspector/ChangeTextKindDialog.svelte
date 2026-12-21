<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { untrack } from 'svelte';
	import {
		describeTextKind,
		listTextKindOptions,
		type TextKind
	} from '#lib/features/articles/text-kind.ts';
	import { describeTextKindChangeFailure } from '../drafts/messages.ts';
	import type {
		PublishedTextKind,
		TextKindChangeOutcome
	} from '../session/published-text-kind.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import Dialog from '../ui/Dialog.svelte';
	import SelectField from '../ui/SelectField.svelte';

	interface Props {
		published: PublishedTextKind;
		onclose: () => void;
	}

	let { published, onclose }: Props = $props();

	const formId = $props.id();

	let dialog: HTMLDialogElement | undefined = $state();
	let chosen = $state<TextKind>(untrack(() => published.textKind));
	let busy = $state(false);
	let outcome = $state.raw<TextKindChangeOutcome | undefined>();

	const changes = $derived(chosen !== published.textKind);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy || !changes) return;
		busy = true;
		outcome = await published.change(chosen);
		busy = false;
		if (outcome.kind === 'changed') dialog?.close();
	}
</script>

<Dialog bind:element={dialog} title={m.studio_text_kind_change_title()} locked={busy} {onclose}>
	{#if outcome?.kind === 'conflict'}
		<p class="notice" role="alert">
			{m.studio_text_kind_notice_conflict({ kind: describeTextKind(published.textKind) })}
		</p>
	{:else if outcome?.kind === 'unconfirmed'}
		<p class="notice" role="alert">{m.studio_address_notice_unconfirmed()}</p>
	{:else if outcome?.kind === 'failed'}
		<p class="notice" role="alert">
			{m.studio_text_kind_notice_failed({
				message: describeTextKindChangeFailure(outcome.failure)
			})}
		</p>
	{/if}
	<form id={formId} onsubmit={submit}>
		<SelectField
			label={m.studio_text_kind_field({ title: published.articleTitle })}
			options={listTextKindOptions()}
			value={chosen}
			disabled={busy}
			onchange={(selected: TextKind) => (chosen = selected)}
		/>
	</form>
	{#if changes}
		<p>
			<strong>
				{m.studio_text_kind_from_to({
					current: describeTextKind(published.textKind),
					chosen: describeTextKind(chosen)
				})}
			</strong>
			{m.studio_text_kind_effect()}
		</p>
	{:else}
		<p>{m.studio_text_kind_choose_another()}</p>
	{/if}
	<p>{m.studio_text_kind_public_note()}</p>

	{#snippet actions()}
		<ActionButton disabled={busy} onclick={() => dialog?.close()}>
			{m.studio_action_cancel()}
		</ActionButton>
		<ActionButton type="submit" form={formId} primary disabled={busy || !changes}>
			{busy
				? m.studio_text_kind_changing()
				: changes
					? m.studio_text_kind_change_to({ kind: describeTextKind(chosen) })
					: m.studio_text_kind_change_title()}
		</ActionButton>
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--studio-gap-5);
	}

	.notice {
		padding: var(--studio-gap-4) var(--studio-gap-5);
		border-inline-start: var(--studio-indicator-width) solid var(--studio-warning);
		background-color: var(--studio-raised);
		overflow-wrap: anywhere;
	}
</style>
