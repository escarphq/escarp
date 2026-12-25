<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import LoadFailure from '#lib/features/account-settings/LoadFailure.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import { isFailureCode } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createBot, loadOwnBots } from './api.ts';
	import { describeBotCreationFailure, describeBotFailure, type BotField } from './failures.ts';
	import RulesConsentField from './RulesConsentField.svelte';
	import {
		normalizeBotUsername,
		normalizeSourceUrl,
		validateBotDescription,
		validateBotUsername,
		validateSourceUrl
	} from './validation.ts';

	let rulesVersion = $state<string | null | undefined>(undefined);
	let loadError = $state<string | null>(null);
	let form = $state<HTMLFormElement>();
	let username = $state('');
	let description = $state('');
	let sourceUrl = $state('');
	let rulesAccepted = $state(false);
	let errors = $state.raw<Partial<Record<BotField, string>>>({});
	let failure = $state<string | null>(null);
	let creating = $state(false);

	onMount(() => {
		void loadRulesVersion();
	});

	async function loadRulesVersion() {
		loadError = null;
		const result = await loadOwnBots();
		if (result.ok) rulesVersion = result.value.currentRulesVersion;
		else loadError = describeBotFailure(result.failure);
	}

	function validate(): Partial<Record<BotField, string>> {
		const problems: Partial<Record<BotField, string>> = {};
		const usernameProblem = validateBotUsername(normalizeBotUsername(username));
		if (usernameProblem) problems.username = usernameProblem;
		const descriptionProblem = validateBotDescription(description);
		if (descriptionProblem) problems.description = descriptionProblem;
		const sourceUrlProblem = validateSourceUrl(normalizeSourceUrl(sourceUrl));
		if (sourceUrlProblem) problems.sourceUrl = sourceUrlProblem;
		if (!rulesAccepted) problems.rules = m.settings_developer_rules_missing();
		return problems;
	}

	async function create(event: SubmitEvent) {
		event.preventDefault();
		if (creating || !rulesVersion) return;
		failure = null;
		errors = validate();
		if (Object.keys(errors).length > 0) {
			await focusFirstInvalidField(form);
			return;
		}
		creating = true;
		const result = await createBot(
			{
				username: normalizeBotUsername(username),
				description: description.trim(),
				sourceUrl: normalizeSourceUrl(sourceUrl)
			},
			rulesVersion
		);
		creating = false;
		if (result.ok) {
			await goto(resolve('/settings/developer/[bot]', { bot: result.value.id }));
			return;
		}
		if (isFailureCode(result.failure, 'bot_rules_unavailable')) {
			rulesVersion = null;
			return;
		}
		const described = describeBotCreationFailure(result.failure);
		if (described.field) {
			errors = { [described.field]: described.message };
			await focusFirstInvalidField(form);
		} else {
			failure = described.message;
		}
	}
</script>

<SettingsPanel
	title={m.settings_developer_create()}
	description={m.settings_developer_create_text()}
>
	<p class="back">
		<a href={resolve('/settings/developer')}>{m.settings_developer_back()}</a>
	</p>
	{#if loadError}
		<LoadFailure
			title={m.settings_developer_load_failed()}
			message={loadError}
			onretry={loadRulesVersion}
		/>
	{:else if rulesVersion === undefined}
		<p class="muted" role="status">{m.settings_developer_loading()}</p>
	{:else if rulesVersion === null}
		<Notice title={m.settings_developer_rules_unavailable_title()}>
			{m.settings_developer_rules_unavailable()}
		</Notice>
	{:else}
		<form method="post" novalidate aria-busy={creating} bind:this={form} onsubmit={create}>
			{#if failure}
				<FormAlert title={m.settings_developer_create_failed()} message={failure} />
			{/if}
			<TextField
				label={m.settings_developer_username()}
				name="bot_username"
				bind:value={username}
				hint={m.settings_developer_username_hint()}
				error={errors.username}
				autocomplete="off"
				autocapitalize="none"
				spellcheck="false"
				required
			/>
			<TextArea
				label={m.settings_developer_description_label()}
				name="bot_description"
				bind:value={description}
				hint={m.settings_developer_description_hint()}
				error={errors.description}
				dir="auto"
				rows={4}
				required
			/>
			<TextField
				type="url"
				label={m.settings_developer_source_url()}
				name="bot_source_url"
				bind:value={sourceUrl}
				hint={m.settings_developer_source_url_hint()}
				error={errors.sourceUrl}
				autocomplete="off"
				spellcheck="false"
			/>
			<RulesConsentField bind:checked={rulesAccepted} error={errors.rules} />
			<div class="actions">
				<Button type="submit" variant="primary" pending={creating}>
					{creating ? m.settings_developer_creating() : m.settings_developer_create()}
				</Button>
			</div>
		</form>
	{/if}
</SettingsPanel>

<style>
	form {
		display: grid;
		gap: var(--space-5);
		max-inline-size: var(--size-auth-column);
	}

	.back {
		font-size: var(--font-size-sm);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.actions {
		display: flex;
	}
</style>
