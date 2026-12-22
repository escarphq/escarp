<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { resolveEnd, type Duration } from '../notice/end-time.ts';
	import { normalizeNote } from '../notice/notice.ts';
	import { createInvitation, type CreatedInvitation, type InvitationKind } from './api.ts';
	import CreatedInvitationDetails from './CreatedInvitationDetails.svelte';
	import { DEFAULT_INVITATION_VALIDITY, listValidityOptions } from './expiry.ts';
	import { describeInvitationFailure, type InvitationField } from './failures.ts';

	interface Props {
		oncreated: () => void;
		onclose: () => void;
	}

	let { oncreated, onclose }: Props = $props();

	const MAX_NOTE_CHARACTERS = 500;
	const MAX_NOTE_LINES = 20;
	const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+$/;

	let form = $state<HTMLFormElement>();
	let kind = $state<InvitationKind>('personal');
	let email = $state('');
	let validity = $state<Duration>(DEFAULT_INVITATION_VALIDITY);
	let exactEnd = $state('');
	let note = $state('');
	let errors = $state.raw<Partial<Record<InvitationField, string>>>({});
	let failure = $state<string | null>(null);
	let creating = $state(false);
	let created = $state.raw<CreatedInvitation | null>(null);
	let result = $state<HTMLElement>();

	function validate(): Partial<Record<InvitationField, string>> {
		const problems: Partial<Record<InvitationField, string>> = {};
		if (kind === 'personal' && !EMAIL_PATTERN.test(email.trim())) {
			problems.email = m.console_invitations_email_invalid();
		}
		const end = resolveEnd({ duration: validity, exactEnd }, new Date());
		if (!end.ok) {
			problems.expires_at =
				end.problem === 'missing' ? m.console_notice_end_missing() : m.console_notice_end_past();
		}
		const trimmedNote = note.trim();
		if (
			Array.from(trimmedNote).length > MAX_NOTE_CHARACTERS ||
			trimmedNote.split('\n').length > MAX_NOTE_LINES
		) {
			problems.note = m.console_invitations_note_invalid();
		}
		return problems;
	}

	async function create(event: SubmitEvent) {
		event.preventDefault();
		if (creating) return;
		failure = null;
		errors = validate();
		if (Object.keys(errors).length > 0) {
			await focusFirstInvalidField(form);
			return;
		}
		const end = resolveEnd({ duration: validity, exactEnd }, new Date());
		creating = true;
		const response = await createInvitation({
			email: kind === 'personal' ? email.trim() : null,
			expiresAt: end.ok ? end.expiresAt : null,
			note: normalizeNote(note)
		});
		creating = false;
		if (response.ok) {
			created = response.value;
			oncreated();
			await tick();
			result?.querySelector('input')?.focus();
			return;
		}
		const described = describeInvitationFailure(response.failure);
		if (described.field) {
			errors = { [described.field]: described.message };
			await tick();
			await focusFirstInvalidField(form);
		} else {
			failure = described.message;
		}
	}
</script>

<Dialog
	title={created ? m.console_invitations_created_title() : m.console_invitations_create()}
	description={created ? undefined : m.console_invitations_create_text()}
	busy={creating}
	{onclose}
>
	{#snippet children(close)}
		{#if created}
			<div bind:this={result}>
				<CreatedInvitationDetails {created} />
			</div>
			<div class="actions">
				<Button variant="primary" onclick={close}>{m.console_invitations_created_done()}</Button>
			</div>
		{:else}
			<form bind:this={form} novalidate aria-busy={creating} onsubmit={create}>
				<SelectField
					label={m.console_invitations_kind()}
					options={[
						{ value: 'personal', label: m.console_invitations_kind_personal_option() },
						{ value: 'transferable', label: m.console_invitations_kind_transferable_option() }
					]}
					hint={kind === 'personal'
						? m.console_invitations_kind_personal_hint()
						: m.console_invitations_kind_transferable_hint()}
					bind:value={kind}
				/>
				{#if kind === 'personal'}
					<TextField
						type="email"
						label={m.console_invitations_email()}
						autocomplete="off"
						spellcheck="false"
						bind:value={email}
						error={errors.email}
					/>
				{/if}
				<SelectField
					label={m.console_invitations_validity()}
					options={listValidityOptions()}
					bind:value={validity}
					error={validity === 'exact' ? undefined : errors.expires_at}
				/>
				{#if validity === 'exact'}
					<TextField
						type="datetime-local"
						label={m.console_notice_exact_label()}
						bind:value={exactEnd}
						error={errors.expires_at}
					/>
				{/if}
				<TextArea
					label={m.console_invitations_note()}
					hint={m.console_invitations_note_hint()}
					bind:value={note}
					dir="auto"
					error={errors.note}
				/>
				{#if failure}
					<FormAlert title={m.console_invitations_create_failed()} message={failure} />
				{/if}
				<div class="actions">
					<Button disabled={creating} onclick={close}>{m.console_cancel()}</Button>
					<Button type="submit" variant="primary" pending={creating}>
						{m.console_invitations_create()}
					</Button>
				</div>
			</form>
		{/if}
	{/snippet}
</Dialog>

<style>
	form {
		display: grid;
		gap: var(--space-4);
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-block-start: var(--space-4);
	}

	form .actions {
		margin-block-start: 0;
	}
</style>
