<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { ACTION_DONE, ACTION_INVALID, failAction } from '../action-outcome.ts';
	import ConsoleActionDialog from '../ConsoleActionDialog.svelte';
	import { MAX_CASE_REFERENCE_LENGTH } from '../redactions/request.ts';
	import { MEDIA_REMOVAL_REASONS, removeMedia, type ModeratedMedia } from './api.ts';
	import { describeMediaFailure } from './failures.ts';
	import { describeRemovalReason } from './labels.ts';
	import { readMediaRemoval, type RemovalDraft } from './removal.ts';

	interface Props {
		media: ModeratedMedia;
		ondone: () => void;
		onstale: () => void;
		onclose: () => void;
	}

	let { media, ondone, onstale, onclose }: Props = $props();

	const NO_REASON = '';

	let draft = $state<RemovalDraft>({ reason: NO_REASON, caseReference: '' });
	let errors = $state<{ reason?: string; caseReference?: string }>({});

	async function remove() {
		const read = readMediaRemoval(draft);
		errors = read.ok ? {} : read.errors;
		if (!read.ok) return ACTION_INVALID;
		const result = await removeMedia(media.id, read.removal);
		if (result.ok) return ACTION_DONE;
		if (result.failure.kind === 'error' && result.failure.code === 'invalid_case_reference') {
			errors = { caseReference: describeMediaFailure(result.failure) };
			return ACTION_INVALID;
		}
		return failAction(result.failure, describeMediaFailure(result.failure));
	}
</script>

{#snippet fields()}
	<SelectField
		label={m.console_media_remove_reason()}
		options={[
			{ value: NO_REASON, label: m.console_media_remove_reason_choose() },
			...MEDIA_REMOVAL_REASONS.map((value) => ({ value, label: describeRemovalReason(value) }))
		]}
		bind:value={draft.reason}
		error={errors.reason}
	/>
	<TextField
		label={m.console_media_remove_case()}
		hint={m.console_redaction_case_hint()}
		maxlength={MAX_CASE_REFERENCE_LENGTH}
		autocomplete="off"
		spellcheck="false"
		bind:value={draft.caseReference}
		error={errors.caseReference}
	/>
{/snippet}

<ConsoleActionDialog
	title={m.console_media_remove_title()}
	description={m.console_media_remove_text()}
	confirmLabel={m.console_media_remove()}
	failureTitle={m.console_media_remove_failed()}
	run={remove}
	{ondone}
	{onstale}
	{onclose}
	{fields}
/>
