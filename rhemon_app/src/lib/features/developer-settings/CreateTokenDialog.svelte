<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { tick } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import Button from '#lib/components/ui/Button.svelte';
	import Dialog from '#lib/components/ui/Dialog.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import PasswordField from '#lib/features/auth/PasswordField.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		BOT_CAPABILITIES,
		createBotToken,
		DEFAULT_TOKEN_LIFETIME_IN_DAYS,
		TOKEN_LIFETIMES_IN_DAYS,
		type Bot,
		type BotCapability,
		type BotToken,
		type TokenLifetime
	} from './api.ts';
	import {
		describeTokenCreationFailure,
		isOutdatedBotFailure,
		type TokenField
	} from './failures.ts';
	import { describeCapability, describeLifetime, describeScopes } from './labels.ts';
	import TokenSecretField from './TokenSecretField.svelte';
	import { MAX_TOKEN_NAME_LENGTH, validateTokenName } from './validation.ts';

	interface Props {
		bot: Bot;
		oncreated: (token: BotToken) => void;
		onclose: () => void;
		onoutdated: () => void;
	}

	let { bot, oncreated, onclose, onoutdated }: Props = $props();

	const onceNoticeId = $props.id();

	const NO_EXPIRY = 'none';
	const lifetimeOptions = [
		...TOKEN_LIFETIMES_IN_DAYS.map((days) => ({
			value: String(days),
			label: describeLifetime(days)
		})),
		{ value: NO_EXPIRY, label: describeLifetime(null) }
	];

	const session = getAccountSession();
	const scopes = new SvelteSet<BotCapability>();

	let form = $state<HTMLFormElement>();
	let name = $state('');
	let lifetime = $state(String(DEFAULT_TOKEN_LIFETIME_IN_DAYS));
	let currentPassword = $state('');
	let passwordVisible = $state(false);
	let errors = $state.raw<Partial<Record<TokenField, string>>>({});
	let failure = $state<string | null>(null);
	let creating = $state(false);
	let created = $state.raw<{ token: BotToken; secret: string } | null>(null);
	let result = $state<HTMLElement>();
	let outdated = false;

	const heldCapabilities = $derived(
		BOT_CAPABILITIES.filter((capability) =>
			bot.capabilities.some((grant) => grant.capability === capability)
		)
	);

	function readLifetime(value: string): TokenLifetime {
		return TOKEN_LIFETIMES_IN_DAYS.find((days) => String(days) === value) ?? null;
	}

	function choose(capability: BotCapability, checked: boolean) {
		if (checked) scopes.add(capability);
		else scopes.delete(capability);
	}

	function validate(): Partial<Record<TokenField, string>> {
		const problems: Partial<Record<TokenField, string>> = {};
		const nameProblem = validateTokenName(name);
		if (nameProblem) problems.name = nameProblem;
		if (currentPassword.length === 0) {
			problems.currentPassword = m.settings_security_current_missing();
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
		creating = true;
		passwordVisible = false;
		const response = await createBotToken(bot.id, {
			name: name.trim(),
			scopes: heldCapabilities.filter((capability) => scopes.has(capability)),
			expiresInDays: lifetime === NO_EXPIRY ? null : readLifetime(lifetime),
			currentPassword
		});
		currentPassword = '';
		creating = false;
		if (response.ok) {
			created = response.value;
			oncreated(response.value.token);
			await tick();
			result?.querySelector('input')?.focus();
			return;
		}
		outdated = isOutdatedBotFailure(response.failure);
		const described = describeTokenCreationFailure(response.failure);
		if (described.field) {
			errors = { [described.field]: described.message };
			await focusFirstInvalidField(form);
		} else {
			failure = described.message;
		}
	}
</script>

<Dialog
	title={created
		? m.settings_developer_token_created_title()
		: m.settings_developer_token_create_title({ username: bot.username })}
	description={created ? undefined : m.settings_developer_token_create_text()}
	busy={creating}
	onclose={() => {
		onclose();
		if (outdated) onoutdated();
	}}
>
	{#snippet children(close)}
		{#if created}
			<div class="created" bind:this={result}>
				<div id={onceNoticeId}>
					<Notice title={m.settings_developer_token_once_title()}>
						{m.settings_developer_token_once_text()}
					</Notice>
				</div>
				<p>
					{m.settings_developer_token_created_summary({
						name: created.token.name,
						scopes: describeScopes(created.token.scopes)
					})}
				</p>
				<TokenSecretField secret={created.secret} describedBy={onceNoticeId} />
			</div>
			<div class="actions">
				<Button variant="primary" onclick={close}>{m.settings_developer_token_done()}</Button>
			</div>
		{:else}
			<form method="post" bind:this={form} novalidate aria-busy={creating} onsubmit={create}>
				<TextField
					label={m.settings_developer_token_name()}
					name="token_name"
					bind:value={name}
					hint={m.settings_developer_token_name_hint({ max: MAX_TOKEN_NAME_LENGTH })}
					error={errors.name}
					autocomplete="off"
					required
				/>
				<fieldset>
					<legend>{m.settings_developer_token_scopes_label()}</legend>
					{#if heldCapabilities.length === 0}
						<p class="muted">{m.settings_developer_token_scopes_none()}</p>
					{:else}
						{#each heldCapabilities as capability (capability)}
							<label class="scope">
								<input
									type="checkbox"
									checked={scopes.has(capability)}
									onchange={(event) => choose(capability, event.currentTarget.checked)}
								/>
								{describeCapability(capability)}
							</label>
						{/each}
						<p class="muted">{m.settings_developer_token_scopes_hint()}</p>
					{/if}
				</fieldset>
				<SelectField
					label={m.settings_developer_token_lifetime()}
					options={lifetimeOptions}
					bind:value={lifetime}
				/>
				<div aria-live="polite">
					{#if lifetime === NO_EXPIRY}
						<Notice tone="danger" title={m.settings_developer_token_no_expiry_title()}>
							{m.settings_developer_token_no_expiry_text()}
						</Notice>
					{/if}
				</div>
				<input
					class="visually-hidden"
					type="text"
					name="username"
					autocomplete="username"
					value={session.account?.username ?? ''}
					readonly
					tabindex="-1"
					aria-hidden="true"
				/>
				<PasswordField
					label={m.settings_security_current()}
					name="current_password"
					bind:value={currentPassword}
					bind:visible={passwordVisible}
					oninput={() => (errors = { ...errors, currentPassword: undefined })}
					hint={m.settings_developer_token_password_hint()}
					error={errors.currentPassword}
					autocomplete="current-password"
					required
				/>
				{#if failure}
					<FormAlert title={m.settings_developer_token_create_failed()} message={failure} />
				{/if}
				<div class="actions">
					<Button disabled={creating} onclick={close}>{m.settings_developer_cancel()}</Button>
					<Button type="submit" variant="primary" pending={creating}>
						{m.settings_developer_token_create()}
					</Button>
				</div>
			</form>
		{/if}
	{/snippet}
</Dialog>

<style>
	form,
	.created {
		display: grid;
		gap: var(--space-4);
	}

	fieldset {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		border: none;
	}

	legend {
		margin-block-end: var(--space-2);
		padding: 0;
		font-weight: var(--font-weight-medium);
	}

	.scope {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.scope input {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		margin: 0;
		accent-color: var(--color-accent);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	p {
		overflow-wrap: anywhere;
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
