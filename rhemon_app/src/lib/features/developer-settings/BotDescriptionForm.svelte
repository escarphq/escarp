<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { ApiOutcome } from '#lib/api/client.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import TextArea from '#lib/components/ui/TextArea.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import SettingsPanel from '#lib/features/account-settings/SettingsPanel.svelte';
	import StatusMessage from '#lib/features/account-settings/StatusMessage.svelte';
	import { isFailureCode } from '#lib/features/account-settings/failures.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { updateBot, type Bot } from './api.ts';
	import { describeBotFailure, isOutdatedBotFailure } from './failures.ts';
	import { normalizeSourceUrl, validateBotDescription, validateSourceUrl } from './validation.ts';

	interface Props {
		bot: Bot;
		onchange: (bot: Bot) => void;
		reload: () => Promise<ApiOutcome<Bot>>;
	}

	let { bot, onchange, reload }: Props = $props();

	let form = $state<HTMLFormElement>();
	let description = $state(untrack(() => bot.description));
	let sourceUrl = $state(untrack(() => bot.sourceUrl ?? ''));
	let descriptionError = $state<string>();
	let sourceUrlError = $state<string>();
	let failure = $state<string | null>(null);
	let conflict = $state(false);
	let saving = $state(false);
	let saved = $state(false);

	const retired = $derived(bot.state === 'retired');
	const changed = $derived(
		description.trim() !== bot.description ||
			normalizeSourceUrl(sourceUrl) !== (bot.sourceUrl ?? null)
	);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		failure = null;
		conflict = false;
		saved = false;
		descriptionError = validateBotDescription(description) ?? undefined;
		sourceUrlError = validateSourceUrl(normalizeSourceUrl(sourceUrl)) ?? undefined;
		if (descriptionError || sourceUrlError) {
			await focusFirstInvalidField(form);
			return;
		}
		saving = true;
		const result = await updateBot(bot.id, bot.version, {
			description: description.trim(),
			sourceUrl: normalizeSourceUrl(sourceUrl)
		});
		if (result.ok) {
			saving = false;
			onchange(result.value);
			description = result.value.description;
			sourceUrl = result.value.sourceUrl ?? '';
			saved = true;
			return;
		}
		if (isFailureCode(result.failure, 'bot_conflict')) {
			const latest = await reload();
			saving = false;
			if (latest.ok) conflict = true;
			else failure = m.settings_developer_conflict_reload_failed();
			return;
		}
		saving = false;
		failure = isFailureCode(result.failure, 'invalid_bot')
			? m.settings_developer_details_invalid()
			: describeBotFailure(result.failure);
		if (isOutdatedBotFailure(result.failure)) await reload();
	}

	function discardChanges() {
		description = bot.description;
		sourceUrl = bot.sourceUrl ?? '';
		conflict = false;
	}
</script>

<SettingsPanel
	title={m.settings_developer_details_title()}
	description={retired ? undefined : m.settings_developer_details_text()}
>
	{#if retired}
		<dl class="details">
			<dt>{m.settings_developer_description_label()}</dt>
			<dd class="description" dir="auto">{bot.description}</dd>
			<dt>{m.settings_developer_source_url()}</dt>
			<dd class="url">{bot.sourceUrl ?? m.settings_developer_source_url_none()}</dd>
		</dl>
	{:else}
		<form method="post" novalidate aria-busy={saving} bind:this={form} onsubmit={save}>
			{#if conflict}
				<div role="alert">
					<Notice tone="danger" title={m.settings_developer_conflict_title()}>
						{m.settings_developer_conflict_text()}
					</Notice>
				</div>
				<div>
					<Button onclick={discardChanges}>{m.settings_developer_conflict_discard()}</Button>
				</div>
			{/if}
			{#if failure}
				<FormAlert title={m.settings_developer_save_failed()} message={failure} />
			{/if}
			<StatusMessage message={saved ? m.settings_developer_saved() : null} />
			<TextArea
				label={m.settings_developer_description_label()}
				name="bot_description"
				bind:value={description}
				oninput={() => (saved = false)}
				hint={m.settings_developer_description_hint()}
				error={descriptionError}
				dir="auto"
				rows={4}
				required
			/>
			<TextField
				type="url"
				label={m.settings_developer_source_url()}
				name="bot_source_url"
				bind:value={sourceUrl}
				oninput={() => (saved = false)}
				hint={m.settings_developer_source_url_hint()}
				error={sourceUrlError}
				autocomplete="off"
				spellcheck="false"
			/>
			<div class="actions">
				<Button type="submit" variant="primary" pending={saving} disabled={!changed && !saving}>
					{saving ? m.common_saving() : m.settings_developer_save()}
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

	.actions {
		display: flex;
	}

	.details {
		display: grid;
		gap: var(--space-1);
		margin: 0;
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		margin: 0 0 var(--space-3);
		overflow-wrap: anywhere;
	}

	.description {
		white-space: pre-line;
	}
</style>
